// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The object behind the window.
//!
//! It hands QML the core's views as JSON (`sioul_core::view`), already in your
//! language, and runs everything slow on background threads: fetching mail,
//! finding servers, testing logins. Results come back to Qt's thread through
//! `qt_thread().queue`. Each mail account has a watcher that keeps its inbox
//! open with IDLE, so a verified code becomes a notification within seconds.

#[allow(unused_imports)]
use crate::files::Probe as _;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use sioul_core::budget::{self, Ledger, MailLine};
use sioul_core::card::ImapOrigin;
use sioul_core::projects::ProjectStore;
use sioul_core::config::{self, Account, Config, Priority, Security};
use sioul_core::i18n::{self, Translator};
use sioul_core::porch::{self, KnownSenders, SenderList, Triaged};
use sioul_core::state::{MoneyState, PorchState};
use sioul_core::{maildir, reading, view};
use crate::{crypto, gmail, mail, outlook, pim, securitykey, work};
use sioul_sync::antivirus::{self, Verdict};
use sioul_sync::{Control, Learned, Report, SyncError, secret};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[cxx_qt::bridge]
pub mod qobject {
    // SAFETY: cxx checks these declarations against the headers they include, when it builds; the types are cxx-qt-lib's.
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, porch)]
        #[qproperty(QString, budgets)]
        #[qproperty(QString, accounts)]
        #[qproperty(QString, blocked)]
        #[qproperty(QString, status)]
        // The status line said in the background (`set_status_background`): an account's or a
        // calendar's sync problem or its server's wait (`reported` here and in pim.rs), or the read
        // mark of a message opened refused for its whole account (mail.rs `act_now`). That very
        // line, set in the same closure as `status` and right before it; `set_status`, and so
        // `tell`, clears it the same way before its own line. The status is a background line
        // while it equals this one: a direct write of `status` (Rust's or QML's) in other words
        // differs from it, so the kind never outlives its line; one in the very same words would
        // be taken for it. A phone gives such a line no bar of its own: the account's card says
        // the account's problem, in its sync's words (StatusLine.qml `backgroundSaid`).
        #[qproperty(QString, status_background)]
        // The status line's answer for a writer's refusal of a file that does not read, composed
        // off the window's thread (`ask_unreadable`): JSON {of, key, line}; "" for any other line.
        #[qproperty(QString, unreadable_answer)]
        // The last routine fetch of mail ("Mail fetched at 10:14."): the refresh button's tip
        // says it, never the status line, which keeps what now is for in sight.
        #[qproperty(QString, synced)]
        #[qproperty(bool, busy)]
        #[qproperty(QString, found)]
        #[qproperty(QString, scouted)]
        #[qproperty(bool, scouting)]
        #[qproperty(QString, form_error)]
        #[qproperty(bool, form_busy)]
        #[qproperty(QString, mail_accounts)]
        #[qproperty(QString, mail_folder)]
        #[qproperty(QString, drafts)]
        // The Mail page's search by conditions: its sentence, what the servers said, the rows (`mailsearch`).
        #[qproperty(QString, mail_search)]
        #[qproperty(QString, undo_line)]
        // The Budgets page's From mail tab: the page last asked (`ledger::ask_mail`).
        #[qproperty(QString, money_mail)]
        #[qproperty(QString, contacts)]
        // The batch running on contacts, or the last one's end (`contactbatch::start`):
        // JSON {running, done, total, line, failed: [{name, why}]}.
        #[qproperty(QString, contacts_batch)]
        // The contacts' import, its step (`contactimport`): JSON {step, line, …}.
        #[qproperty(QString, contacts_import)]
        // The batches on contacts of the last thirty days (`contactbatch::show_batches`):
        // JSON [{id, line, partly, why_not, ask}], newest first.
        #[qproperty(QString, contacts_batches)]
        // The Contacts page's duplicates (`duplicates::find`), looked for off the window's thread when asked.
        #[qproperty(QString, duplicates)]
        #[qproperty(QString, agenda)]
        // The conflict notices to say now (`pim::overlaps_of`): those someone else's change made,
        // once, at an admin window, for the Porch; made with the agenda, off the window's thread.
        #[qproperty(QString, overlaps)]
        // A re-plan due after a write (`work::replan_asked`), until its publish or the end of its
        // run: the timeline keeps what was let go drawn there meanwhile (review of 590eb18, later 2).
        #[qproperty(bool, replan_due)]
        // The Health page, the Porch's doses (today's not marked yet, and those due
        // while Sioul was closed: `health::missed`), today's meals and naps
        // (`health::show_health`), made off the window's thread: they read the
        // doses' record and your other devices' claims.
        #[qproperty(QString, health_view)]
        #[qproperty(QString, missed_view)]
        #[qproperty(QString, needs_view)]
        // Today's doses as one reading has them (`health::DosesToday`): each
        // dose's key, its day and minute, its states given ahead and their
        // words, never a medicine's name; and when it was read (Unix seconds),
        // apart, so that the marks change only when a row does. The agenda's
        // views read them.
        #[qproperty(QString, dose_marks)]
        #[qproperty(f64, dose_read_at)]
        // Today's doses for their card (`health::dose_cards_of`, DoseCard.qml):
        // each as Health's list has it, whether marked and the doubt, with its
        // medicine named in full; from the same read as the marks.
        #[qproperty(QString, dose_cards)]
        #[qproperty(QString, tasks)]
        // The tasks whose writes are under way or failed, by UID (`taskwrites::shown`):
        // {saving, problem, failed}; "" when none, the usual case.
        #[qproperty(QString, task_saves)]
        #[qproperty(QString, notes)]
        #[qproperty(QString, focus_session)]
        #[qproperty(QString, reading)]
        // The optional features (docs/features.md, `features::Features::json`): what to hide
        // (`hidden`: places, kinds, views, sections, parts), each feature's state, and `offer`, a
        // feature offered now (the owner's decision 8: once per feature, a week apart), else null; "" until
        // first read, off the window's thread (`features_now`).
        #[qproperty(QString, features)]
        // The notes folder as this device finds it, as JSON (`Config::notes_folder`):
        // {"state": "ready" | "unreadable" | "unset", "path"}; "" until first found.
        // The Notes page asks for it when it is not ready (FolderNeeded.qml).
        #[qproperty(QString, notes_folder)]
        // Where Sioul's lists are and the move out of the notes folder stands, as JSON
        // (`storage::view_json`): read again each minute off the window's thread; "" until
        // first found. The window of the move (StorageMove.qml) shows itself once from it.
        #[qproperty(QString, storage_move)]
        // What this device is for what follows you: "phone", "tablet" or "computer" (devicekind.rs).
        // Never the layout, which follows the window's size (main.qml's `compact`).
        #[qproperty(QString, device_kind)]
        // Whether this system has calls and texts (devicekind.rs): a phone, a tablet with a SIM.
        #[qproperty(bool, telephony)]
        // Whether a hardware keyboard is attached, followed live on Android (devicekind.rs): the keys' hint.
        #[qproperty(bool, keyboard)]
        // The room the phone's on-screen keyboard takes at the window's bottom, in points, 0 when
        // it is down (devicekind.rs, KeyboardRoom.java): main.qml leaves it under every page.
        #[qproperty(i32, keyboard_room)]
        // Tags' looks (docs/looks.md): {type: {key: {icon, colour, coloured}}}, as the shared
        // settings keep them (`tag_looks_json`); read again as the settings change (changes.rs).
        #[qproperty(QString, tag_looks)]
        #[qproperty(bool, realtime)]
        // Put away on a phone (in the background): the pages' clocks and reloads stop until it is back.
        #[qproperty(bool, away)]
        #[qproperty(QString, mode)]
        #[qproperty(QString, forecast)]
        #[qproperty(QString, places_found)]
        // The groups Sioul noticed, for Mail ▸ ⚙ ▸ Topics (`topics::find_groups`).
        #[qproperty(QString, topic_groups)]
        // The Time page as last asked (`show_time_page`), made off the window's thread.
        #[qproperty(QString, time_view)]
        // The Projects page as last asked (`show_projects_page`), made off the window's thread:
        // {open, rows, filter, shown, routes, profile}.
        #[qproperty(QString, projects_view)]
        // Settings ▸ Extensions as last made (`extensions::page`): what the signed list offers, this device's record of each.
        #[qproperty(QString, extensions)]
        // A sign-in page an extension asked for, on a computer (SignInWindow.qml): {open, watch, host}; "" for none.
        #[qproperty(QString, sign_in_page)]
        // A credentials sign-in form an extension asked for (ExtensionSignIn.qml), on every device: {id, name, fields, french}; "" for none.
        #[qproperty(QString, extension_sign_in_form)]
        type Sioul = super::SioulRust;

        /// A sentence of the interface, in your language.
        #[qinvokable]
        fn text(self: &Sioul, id: &QString) -> QString;

        /// The same, with one named argument.
        #[qinvokable]
        fn text_with(self: &Sioul, id: &QString, name: &QString, value: &QString) -> QString;

        /// A section of the guide built into Sioul, by its address
        /// ("settings#hours"), as the manual's sheet shows it (manual.rs,
        /// ManualSheet.qml): JSON, "" when there is none.
        #[qinvokable]
        fn manual_section(self: &Sioul, address: &QString) -> QString;

        /// The guide's best sections for a few words, as JSON; with none, the
        /// window's places in the guide's order.
        #[qinvokable]
        fn manual_find(self: &Sioul, words: &QString) -> QString;

        /// A counted message, its plural chosen by `n` (`$n`, `$count`, `$countf`…: `Translator::counted`).
        #[qinvokable]
        fn text_counted(self: &Sioul, id: &QString, n: i32) -> QString;

        /// A sentence with several arguments, given as a JSON object of names and values.
        #[qinvokable]
        fn text_args(self: &Sioul, id: &QString, args: &QString) -> QString;

        /// Shows what is on disk, then starts a watcher per mail account.
        #[qinvokable]
        fn start(self: Pin<&mut Sioul>);

        /// Computes the views again: windows open and close, codes expire.
        #[qinvokable]
        fn refresh(self: Pin<&mut Sioul>);

        /// Fetches mail now, and restarts watchers that stopped.
        #[qinvokable]
        fn sync_now(self: Pin<&mut Sioul>);

        /// Opens the Porch outside an admin window, until "Done for now".
        #[qinvokable]
        fn open_anyway(self: Pin<&mut Sioul>);

        /// Closes the Porch on what it shows.
        #[qinvokable]
        fn done(self: Pin<&mut Sioul>);

        /// Reads a message for the reading pane off the window's thread, so
        /// that a large or hostile one never holds the window (and the
        /// doses' reminders with it): `message_read` brings it.
        #[qinvokable]
        fn read_message(self: Pin<&mut Sioul>, key: &QString);

        /// Brings the pictures of the network a message shows, off the
        /// window's thread, and reads it again with them (`message_read`);
        /// `always` also keeps its sender among those whose pictures come
        /// without asking (`[mail] images_from`), when the sender can be judged.
        #[qinvokable]
        fn load_images(self: Pin<&mut Sioul>, key: &QString, always: bool);

        /// Finds a message for the window's one opener (`window.openMail`,
        /// openmail.rs) off the window's thread, by its reference as JSON
        /// ({address, account, folder, uid, file} or {invitation, organizer}):
        /// `message_found` brings the answer under `ticket`.
        #[qinvokable]
        fn find_message(self: Pin<&mut Sioul>, ticket: i32, asked: &QString);

        /// Has the antivirus check an attachment, then opens it with the desktop's application.
        #[qinvokable]
        fn open_attachment(self: Pin<&mut Sioul>, key: &QString, index: i32);

        /// Has the antivirus check an attachment, then copies it into the downloads folder.
        #[qinvokable]
        fn save_attachment(self: Pin<&mut Sioul>, key: &QString, index: i32);

        /// Opens, saves (1) or keeps as a paper (2) an attachment without a check: there is no antivirus,
        /// and you said to go on.
        #[qinvokable]
        fn attachment_unchecked(self: Pin<&mut Sioul>, key: &QString, index: i32, what: i32);

        /// Has the antivirus check an attachment, then keeps it in the papers wallet; `paper_kept` follows.
        #[qinvokable]
        fn keep_attachment_as_paper(self: Pin<&mut Sioul>, key: &QString, index: i32);

        /// Whether attachments open here without an antivirus check: a phone has
        /// none Sioul can call (`attachments`); the Reader says so.
        #[qinvokable]
        fn attachments_unscanned(self: &Sioul) -> bool;

        /// The words above a message's attachments: how they are checked
        /// here, naming the system's antivirus (`attachments::label`).
        #[qinvokable]
        fn attachments_scan_words(self: &Sioul) -> QString;

        /// The papers wallet, as JSON (`papers::view`).
        #[qinvokable]
        fn papers(self: &Sioul) -> QString;

        /// A bookmarks' call (`bookmarks::call`), made on the bookmarks' own
        /// thread, never on the window's (everything it does opens the sealed
        /// store): its ticket now, its answer by `bookmarks_answered`. Actions:
        /// "page", "card", "add", "change", "remove", "folder",
        /// "capture-start", "capture-page", "capture-go-on", "capture-end",
        /// "capture-set", "capture-text", "capture-drop", "export", "import"; `args` a JSON object.
        #[qinvokable]
        fn bookmarks_call(self: &Sioul, action: &QString, args: &QString) -> i32;

        /// The folder the web view saves each captured page into (Chromium writes it by its path).
        #[qinvokable]
        fn capture_hold(self: &Sioul) -> QString;

        /// While a whole website is captured from `start`, why the view may
        /// not go to `address` (another host, or one `capture::site_refusal`
        /// refuses: a private address); "" when it may. Pure parsing, no
        /// network: asked by the view for each main-frame navigation.
        #[qinvokable]
        fn capture_navigation_refused(self: &Sioul, start: &QString, address: &QString) -> QString;

        /// The Supplies page, as JSON (`supplies::page`): its calm view, every supply, the archived.
        #[qinvokable]
        fn supplies_page(self: &Sioul) -> QString;

        /// A supply's acts on its side card's block and the Stocks page's code read, made by the
        /// forms' thread, never the window's (`supplies::act`): "received", "count", "arrived",
        /// "lot", "lot-count", "save", "field", "code-read", "compare", each with its JSON. Told
        /// by `thing_written` with `token`, the answer {kind "supply", act, id, problem, …}.
        #[qinvokable]
        fn supply_act(self: &Sioul, token: &QString, act: &QString, json: &QString);

        /// A task's supplies, as JSON (`supplies::task_supplies`): for the
        /// status line after a tick, and "How many came in?"; "null" when gone.
        #[qinvokable]
        fn task_supplies(self: &Sioul, uid: &QString) -> QString;

        /// What a task done used, said again (JSON [{id, quantity}]); returns what went wrong, else "".
        #[qinvokable]
        fn set_supplies_used(self: Pin<&mut Sioul>, uid: &QString, uses: &QString) -> QString;

        /// How many came in, for a task to resupply done; returns what went wrong, else "".
        #[qinvokable]
        fn supply_arrived(self: Pin<&mut Sioul>, uid: &QString, quantity: &QString) -> QString;

        /// The supplies' own fields, as JSON (`supplies::fields`), for a new supply's form.
        #[qinvokable]
        fn supply_fields(self: &Sioul) -> QString;

        /// Each code a reader found, said in words for the card to list
        /// them (`supplies::codes_said`): JSON [{line, can_look_up}].
        #[qinvokable]
        fn supply_codes_said(self: &Sioul, codes: &QString) -> QString;

        /// "Look it up", on the person's press: the answer comes by `supply_found`.
        #[qinvokable]
        fn supply_look_up(self: Pin<&mut Sioul>, ean: &QString);

        /// A project's models of task, for its routes' lines, as JSON
        /// (`routetasks::models`): [{id, name, summary, missing}].
        #[qinvokable]
        fn route_models(self: &Sioul, project: &QString) -> QString;

        /// The household, as JSON (`persons::household`): you first, the
        /// others, children's other parents apart, the relations a form offers.
        #[qinvokable]
        fn household(self: &Sioul) -> QString;

        /// The Porch's card of the persons made from older texts said: never shown again here
        /// (`persons::made_said`, by the forms' thread). The card itself is asked
        /// (`persons-made`, `persons::made_card`: JSON `[{id, name, from}]`, `[]` none).
        #[qinvokable]
        fn persons_made_said(self: &Sioul);

        /// "Open to AI agents" on a person's page; returns what went wrong, else "".
        #[qinvokable]
        fn set_person_agents(self: Pin<&mut Sioul>, id: &QString, on: bool) -> QString;

        /// "Health reaches AI agents" on a person's page; returns what went wrong, else "".
        #[qinvokable]
        fn set_person_agents_health(self: Pin<&mut Sioul>, id: &QString, on: bool) -> QString;

        /// A person's act on their page or in the household, made by the forms' thread, never
        /// the window's (`persons::act_off`): "link-card" {id, uid, linked} (a card linked to
        /// them, one person's at a time, or taken off them), "not-a-person" {id} ("This is not a
        /// person"), "same-as" {keep, other} ("Same as…": `other` joined into `keep`),
        /// "handover" {id, age} (a hand-over line shown, said for good at 16 and 18), and since
        /// review 63 R63-10 "end" {id, ending},
        /// "keeps" {id, folder}, "agenda-person" {place, field, person}, "make-person-of" {name},
        /// "letter-for" {letter, persons}. Told by `thing_written` with `token`: {kind "person",
        /// id, act, problem, …what the act gives}.
        #[qinvokable]
        fn person_act(self: &Sioul, token: &QString, act: &QString, json: &QString);

        /// « I am here » on Now (`here::say`): one of the person's places by its id, "away" for
        /// none of them, "" to take back what they said. Written by the forms' thread; Now follows.
        #[qinvokable]
        fn say_place(self: &Sioul, place: &QString);

        /// A site's person, by id ("" nobody): the one you open it for; returns what went wrong, else "".
        #[qinvokable]
        fn set_site_for(self: Pin<&mut Sioul>, site: &QString, person: &QString) -> QString;

        /// The person a site is opened for, as JSON {id, name}, or "null".
        #[qinvokable]
        fn site_person(self: &Sioul, site: &QString) -> QString;

        /// Lets a sender in: they leave the screener.
        #[qinvokable]
        fn let_in(self: Pin<&mut Sioul>, address: &QString);

        /// Blocks an address, or `@domain`: their mail is set aside for good.
        #[qinvokable]
        fn block(self: Pin<&mut Sioul>, entry: &QString);

        /// Blocks an address, or `@domain`, from one of their messages (its
        /// file, `key`): as `block`, and the message goes into the spam filter's label log.
        #[qinvokable]
        fn block_from(self: Pin<&mut Sioul>, entry: &QString, key: &QString);

        /// Out of the blocked list; written neutral when a category or a domain would still block it.
        #[qinvokable]
        fn unblock(self: Pin<&mut Sioul>, entry: &QString);

        /// An address or a pattern marked "safe", "neutral", "restricted" or
        /// "blocked", out of the three other lists; "": out of every list, its
        /// categories, else its domain, deciding (docs/porch.md).
        #[qinvokable]
        fn set_standing(self: Pin<&mut Sioul>, entry: &QString, standing: &QString);

        /// Who an address is: "safe", "neutral", "restricted", "blocked" or "stranger".
        #[qinvokable]
        fn standing(self: &Sioul, address: &QString) -> QString;

        /// "Their mail" for a person (`addresses`: a JSON array of theirs, or
        /// one): where they stand and why, the choices with their times (`senders`).
        #[qinvokable]
        fn standing_of(self: &Sioul, addresses: &QString) -> QString;

        /// "Their mail" chosen for every address given (a JSON array, or one):
        /// a list's name, or "" for "As their categories say".
        #[qinvokable]
        fn set_standing_of(self: Pin<&mut Sioul>, addresses: &QString, standing: &QString);

        /// "Their list" chosen for a contact's card, all their addresses and
        /// numbers: a list's name, or "" for "As their categories say".
        #[qinvokable]
        fn set_person(self: Pin<&mut Sioul>, key: &QString, standing: &QString);

        /// Writes the line a message about money stands for into a budget.
        #[qinvokable]
        fn add_mail_line(self: Pin<&mut Sioul>, key: &QString, budget: &QString);

        /// Leaves a message about money out of the budgets.
        #[qinvokable]
        fn ignore_mail_line(self: Pin<&mut Sioul>, key: &QString);

        /// Finds the IMAP server of an address; the answer comes in `found`.
        #[qinvokable]
        fn discover(self: Pin<&mut Sioul>, address: &QString);

        /// The same, for an address you say is at Microsoft (Microsoft 365)
        /// when discovery found nothing: its mail first goes through another
        /// service, so its domain's MX does not say it (docs/microsoft.md).
        #[qinvokable]
        fn discover_at_microsoft(self: Pin<&mut Sioul>, address: &QString);

        /// An account switched on or off: off, it keeps its settings and is
        /// neither synced nor shown. Returns what went wrong, if anything.
        #[qinvokable]
        fn set_account_enabled(self: Pin<&mut Sioul>, id: &QString, on: bool) -> QString;

        /// What the server of an address offers (mail, calendars and contacts,
        /// a Nextcloud's apps), into `scouted`, as JSON.
        #[qinvokable]
        fn scout_account(self: Pin<&mut Sioul>, address: &QString);

        /// Mail added to an address that has calendars and contacts already, with their password.
        #[qinvokable]
        fn add_mail_like(self: Pin<&mut Sioul>, address: &QString, host: &QString, port: i32, security: &QString, login: &QString);

        /// Tests the login, keeps the password in the keyring, adds the account.
        #[qinvokable]
        fn add_account(self: Pin<&mut Sioul>, address: &QString, host: &QString, port: i32, security: &QString, login: &QString, password: &QString);

        /// `add_account`, from the form's fields as JSON (address, host, port,
        /// security, login, password), with the sending server typed there
        /// (smtp_host, smtp_port, smtp_security): an empty `smtp_host` leaves
        /// it to be found at the first message sent; one given is signed in
        /// to before anything is kept, port 0 being the usual one for its
        /// encryption.
        #[qinvokable]
        fn add_mail_account(self: Pin<&mut Sioul>, fields: &QString);

        /// Adds a web-only mailbox.
        #[qinvokable]
        fn add_portal(self: Pin<&mut Sioul>, name: &QString, url: &QString);

        /// Removes an account and its password; its mail stays on disk. A
        /// Microsoft account's sign-in is forgotten, and its mail on this
        /// device too when `delete_mail` (docs/microsoft.md).
        #[qinvokable]
        fn remove_account(self: Pin<&mut Sioul>, id: &QString, delete_mail: bool);

        /// An account's password given on this device (one come from another
        /// device arrives without it): tested with its server, then kept;
        /// `account_password_done` says how it went.
        #[qinvokable]
        fn set_account_password(self: Pin<&mut Sioul>, id: &QString, password: &QString, confirmed: &QString);

        /// A mail account's servers corrected, its password typed again for them
        /// (`sioul_sync::servers`), from AccountServers.qml's fields as JSON; both are signed in
        /// to before anything changes, off the window's thread; `account_servers_done` says how it went.
        #[qinvokable]
        fn set_account_servers(self: Pin<&mut Sioul>, id: &QString, fields: &QString);

        /// Ranks an account's mail: "above", "average" or "below".
        #[qinvokable]
        fn set_priority(self: Pin<&mut Sioul>, id: &QString, priority: &QString);

        /// Shows a folder of an account: everything kept, newest first, its first
        /// `rows` rows (one more page as the list's end shows); `query` searches it.
        #[qinvokable]
        fn open_folder(self: Pin<&mut Sioul>, account: &QString, folder: &QString, rows: i32, query: &QString);

        /// Shows the mailbox, every address's mail in time order: `ask` as JSON
        /// (`mailbox::Ask`: chip, query, rows, fresh, topic), through this
        /// device's filter (`mail::mailbox_filter`); "" while Mail does not show
        /// it (nothing is made meanwhile). Its pages come by `mailbox_page`. The
        /// chip chosen is kept on this device.
        #[qinvokable]
        fn open_mailbox(self: Pin<&mut Sioul>, ask: &QString);

        /// The areas ticked in Mail's filter ("work+leisure", "" for none): kept
        /// until the hours change, a day at most. The window asks the mailbox again.
        #[qinvokable]
        fn tick_mail_areas(self: Pin<&mut Sioul>, areas: &QString);

        /// "As the hours say": the areas you ticked in Mail's filter forgotten.
        #[qinvokable]
        fn mail_areas_as_hours(self: Pin<&mut Sioul>);

        /// An address switched on or off in Mail's filter, by its id.
        #[qinvokable]
        fn switch_mail_address(self: Pin<&mut Sioul>, id: &QString, on: bool);
        /// A list's "By conversation" switch ("mailbox", "folder", "search"), kept on this device.
        #[qinvokable]
        fn switch_mail_threads(self: Pin<&mut Sioul>, list: &QString, on: bool);

        /// The mailbox shows on a phone: the other folders' round asked at once,
        /// as "Sync now" asks it, said nowhere (decision 19); once a minute at most.
        #[qinvokable]
        fn bring_folders(self: Pin<&mut Sioul>);

        /// The mailbox's chip as last chosen on this device: JSON {chip, …}.
        #[qinvokable]
        fn mailbox_view(self: &Sioul) -> QString;

        /// An address's mark's colour in the mailbox (0 to 7, one of the palette's;
        /// -1: as its rank gives it); returns what went wrong, else "".
        #[qinvokable]
        fn set_account_colour(self: Pin<&mut Sioul>, id: &QString, colour: i32) -> QString;

        /// A message was opened: it is marked read, on the mail acts' worker (I/O audit #9:
        /// its file found and renamed on the window's thread before); on a device that is
        /// not for its address, read here only (`mail::opened`). Answered by `message_opened`.
        #[qinvokable]
        fn opened(self: Pin<&mut Sioul>, key: &QString);

        /// Does something to a message: "read", "unread", "flag", "unflag" at once;
        /// "archive", "trash", "junk", "not-junk", "not-spam" (mail set aside as
        /// spam, back in its lane), "move" (to `target`) after ten seconds to undo;
        /// "forged" (into its account's folder for forged mail) and "genuine"
        /// (its sender passes for the name it used, back in the inbox).
        #[qinvokable]
        fn act(self: Pin<&mut Sioul>, key: &QString, action: &QString, target: &QString);

        /// The folder usurped mail of `account` goes into: one of its folders
        /// (`name`), or one made under the name typed (`create`). Never made
        /// by Sioul by itself (docs/porch.md, "Forged mail"). Asked while
        /// choosing Usurped on the message `key` ("" for none): once the
        /// folder is set, that message is read again, so its card shows the
        /// folder, and moved there, with Undo.
        #[qinvokable]
        fn forged_folder(self: Pin<&mut Sioul>, account: &QString, name: &QString, create: bool, key: &QString);

        /// The same act on several messages (a JSON list of keys; a mailbox row's
        /// keys as a list within it, one message), under one "Undo".
        #[qinvokable]
        fn act_many(self: Pin<&mut Sioul>, keys: &QString, action: &QString);

        /// Messages (a JSON list of keys; a mailbox row's keys as a list within it,
        /// of which one copy moves) into a folder of an account, theirs or another.
        #[qinvokable]
        fn move_messages(self: Pin<&mut Sioul>, keys: &QString, account: &QString, folder: &QString);

        /// Searches the mail by conditions (`mailsearch::Search`, as JSON): the
        /// mail here at once, the servers after a pause in typing, or at once
        /// (`now`); `mailSearch` follows.
        #[qinvokable]
        fn search_mail(self: Pin<&mut Sioul>, search: &QString, now: bool);

        /// Closes the search: the page shows its folder again.
        #[qinvokable]
        fn clear_mail_search(self: Pin<&mut Sioul>);

        /// Brings a message the search found on its server only here; `mailSearch` then names its file.
        #[qinvokable]
        fn bring_message(self: Pin<&mut Sioul>, key: &QString);

        /// What the search's column offers (fields, comparisons, your addresses and folders), as JSON.
        #[qinvokable]
        fn mail_search_fields(self: &Sioul) -> QString;

        /// Leaves the list a message comes from (docs/client.md, "Unsubscribing"):
        /// one click or a message after ten seconds to undo; returns the web page
        /// to open in the browser when the list takes it only there, else "".
        #[qinvokable]
        fn unsubscribe(self: Pin<&mut Sioul>, key: &QString) -> QString;

        /// Cancels the newest act still waiting.
        #[qinvokable]
        fn undo(self: Pin<&mut Sioul>);

        /// The window closes: what waits is done now.
        #[qinvokable]
        fn flush(self: Pin<&mut Sioul>);

        /// Starts a draft ("new", "reply", "reply-all", "forward"); returns its name, or "" when it cannot.
        #[qinvokable]
        fn compose(self: Pin<&mut Sioul>, kind: &QString, key: &QString, account: &QString) -> QString;

        /// A draft as the writing window shows it, as JSON.
        #[qinvokable]
        fn draft(self: &Sioul, id: &QString) -> QString;

        /// Saves what the writing window holds (JSON), off the window's thread
        /// (`draftswriter`): returns "" at once, or what stops it (the text
        /// unreadable); "Saved at 14:02" or what went wrong comes with
        /// `draft_written`.
        #[qinvokable]
        fn save_draft(self: Pin<&mut Sioul>, edit: &QString) -> QString;

        /// Attaches a file (a `file://` URL), off the window's thread: returns
        /// "" at once; what went wrong, if anything, comes with `draft_written`.
        #[qinvokable]
        fn attach(self: Pin<&mut Sioul>, id: &QString, url: &QString) -> QString;

        /// A picture for a draft's text, off the window's thread: the file at
        /// `url`, or, "" given, the clipboard's when it holds a picture and no
        /// words. Whether there is one; the Markdown that names it, or what
        /// went wrong, comes with `draft_written` ("pictured").
        #[qinvokable]
        fn text_picture(self: Pin<&mut Sioul>, id: &QString, url: &QString) -> bool;

        /// Takes an attachment off a draft: one added, or one a forward carries;
        /// off the window's thread, its window told by `draft_written`.
        #[qinvokable]
        fn detach(self: Pin<&mut Sioul>, id: &QString, index: i32, forwarded: bool);

        /// What the Markdown becomes, for the preview of a note (the day's review).
        #[qinvokable]
        fn preview(self: &Sioul, markdown: &QString) -> QString;

        /// A message's text as its HTML version leaves (`compose::mail_html`),
        /// for the writing window's Preview: a picture of this computer as
        /// its words, as the recipients get it, never drawn from its file;
        /// those kept with the draft `id` drawn, as they leave with it.
        #[qinvokable]
        fn mail_preview(self: &Sioul, id: &QString, markdown: &QString) -> QString;

        /// The signature of `account` as it leaves below the text of the
        /// draft `id`, for that Preview (`mail::signature_below`).
        #[qinvokable]
        fn signature_below(self: &Sioul, id: &QString, account: &QString) -> QString;

        /// The message answered or forwarded as it leaves below the text of
        /// the draft `id`, for that Preview (`mail::quote_below`).
        #[qinvokable]
        fn quote_below(self: &Sioul, id: &QString) -> QString;

        /// The same in Markdown quote lines, for « Quote in the text »
        /// (`mail::quote_in_text`); "" when it cannot be.
        #[qinvokable]
        fn quote_in_text(self: &Sioul, id: &QString) -> QString;

        /// The clipboard's formatted text as Markdown (`frommarkup::pasted`);
        /// "" when its plain text says as much, and is what to paste.
        #[qinvokable]
        fn pasted_markdown(self: &Sioul) -> QString;

        /// The writing window's text once « From » changes: the signature of
        /// the address before gives way to the new one's
        /// (`compose::Draft::signature_swapped`); a pure function of its words.
        #[qinvokable]
        fn signature_swapped(self: &Sioul, body: &QString, before: &QString, after: &QString) -> QString;

        /// The notes of a task or an event, their Markdown drawn safely
        /// (`description::description_html`): no HTML, no picture, links for
        /// the browser; with `tickable`, each box of their checklist a link
        /// `sioul-check:<line>` (`description_html_tickable`).
        #[qinvokable]
        fn description_html(self: &Sioul, markdown: &QString, tickable: bool) -> QString;

        /// An item of a checklist ticked, by its line in the notes: of a task
        /// (`kind` "task", `key` its UID) or an event ("event", its file);
        /// `state` "toggle", "done", "open" or "skipped". Returns what went wrong, else "".
        /// A task's is written off the window's thread (`tick_item`).
        #[qinvokable]
        fn check_item(self: Pin<&mut Sioul>, kind: &QString, key: &QString, line: i32, state: &QString) -> QString;

        /// The notes as a tick on `line` leaves them, for a card to show at
        /// once (`work::ticked_json`): {"notes", "mark", "words"}, or {"error"}.
        /// Nothing read or written.
        #[qinvokable]
        fn ticked_notes(self: &Sioul, notes: &QString, line: i32, state: &QString) -> QString;

        /// An item of a task's checklist given `state` ("done", "open",
        /// "skipped", "toggle"), its words as the card showed them (`words`):
        /// queued on the task's line and written off the window's thread,
        /// with Undo (`work::check_item`); `items_changed` then has its cards
        /// read it again, and no list, plan or agenda is made again. An
        /// event's ("event", its file) as `check_item`. Returns what went wrong now, else "".
        #[qinvokable]
        fn tick_item(self: Pin<&mut Sioul>, kind: &QString, key: &QString, line: i32, state: &QString, words: &QString) -> QString;

        /// Sends after ten seconds to undo; returns what stops it now, else "".
        #[qinvokable]
        fn send(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// Deletes a draft after ten seconds to undo.
        #[qinvokable]
        fn discard(self: Pin<&mut Sioul>, id: &QString);

        /// The writing window closed.
        #[qinvokable]
        fn draft_closed(self: Pin<&mut Sioul>, id: &QString);

        /// Where a message is: its account and folder, as JSON.
        #[qinvokable]
        fn place(self: &Sioul, key: &QString) -> QString;

        /// The message as it came, for "Show the source".
        #[qinvokable]
        fn source(self: &Sioul, key: &QString) -> QString;

        /// The form « Name and signature » of an address (`signatures::call`):
        /// "form" (`args` the address's id), "photo" or "logo" (a file chosen,
        /// its address), "save" (the form, as JSON): a ticket now, the answer
        /// by `signature_answered`, made off the window's thread.
        #[qinvokable]
        fn signature_call(self: &Sioul, action: &QString, args: &QString) -> i32;

        /// That form's preview, {"html", "problem"}: made of its words and
        /// the pictures it holds, no file read.
        #[qinvokable]
        fn signature_preview(self: &Sioul, form: &QString) -> QString;

        /// For development and documentation: the folder in `SIOUL_GRAB`, where
        /// the window saves each page as an image before quitting; empty otherwise.
        #[qinvokable]
        fn grab_folder(self: &Sioul) -> QString;

        /// Shows the contacts matching `query` (names, addresses, numbers, organisations).
        #[qinvokable]
        fn search_contacts(self: Pin<&mut Sioul>, query: &QString);

        /// Deletes a contact after ten seconds to undo.
        #[qinvokable]
        fn delete_contact(self: Pin<&mut Sioul>, key: &QString);

        /// Loads the photo a contact's card names on the web (`url`, its
        /// `photo_web`), because you asked, and keeps it; the contacts show it then.
        #[qinvokable]
        fn load_contact_photo(self: Pin<&mut Sioul>, url: &QString);

        /// What hours typed read as (`offices::read_hours`): JSON {written,
        /// short, lines, days, rest, holidays_off, holidays_said, doubt}.
        #[qinvokable]
        fn read_hours(self: &Sioul, text: &QString) -> QString;

        /// An office's hours' acts on its card, made by the forms' thread, never the window's
        /// (`offices::act`): "mark" {key} ("This is an office, a shop or a practice", the card
        /// marked as an organisation's: {"ok"}), "call-back" {key} (the task "Call ‹name›":
        /// {"uid"}, or {"again"} for a second press within a second), "pick" {key, found} (one
        /// office of "Is it this one?", its hours on the card: {"ok", "changed", "ticked",
        /// "offers"}), "add" {key, what, value} (a number or an address a lookup found, added:
        /// {"ok"}), "save" {key, typed} (the hours typed in its form, {open, phone, note,
        /// holidays_open}: {"ok", "changed", "ticked"}); each {"error"} when refused. Told by
        /// `thing_written` with `token`, the answer with {kind "hours", act, key}.
        #[qinvokable]
        fn hours_act(self: &Sioul, token: &QString, act: &QString, json: &QString);

        /// Looks a card's hours up because the person pressed Look up (JSON
        /// `hourslookup::Asked`, the words they saw, and `press`, its number);
        /// the answer comes in `hours_found`, the press's number in it.
        #[qinvokable]
        fn look_up_hours(self: Pin<&mut Sioul>, key: &QString, asked: &QString);

        /// « Chercher un lieu » opened (`placesearch::begin`): the answer
        /// {kind: "begin", where, map, map_name, offline} comes in `place_search_said`.
        #[qinvokable]
        fn place_search_begin(self: Pin<&mut Sioul>);

        /// Places searched on the person's press (JSON {what, where, press}):
        /// the answer {kind: "found", press, found, failed} comes in `place_search_said`.
        #[qinvokable]
        fn search_places(self: Pin<&mut Sioul>, asked: &QString);

        /// One place of the answer picked (JSON, as given): its card made, or
        /// the one there already; {kind: "made", press, place, words, uid, name}
        /// or {kind: "made", press, error} comes in `place_search_said`.
        #[qinvokable]
        fn make_place_card(self: Pin<&mut Sioul>, place: &QString, press: i32);

        /// Shows the contacts of one category only; empty: all of them.
        #[qinvokable]
        fn show_contacts_category(self: Pin<&mut Sioul>, category: &QString);

        /// The Contacts page's filters (JSON, `contactfilter::Filter`): kept on this device, the list shown again.
        #[qinvokable]
        fn set_contacts_filter(self: Pin<&mut Sioul>, filter: &QString);

        /// What a batch on the cards selected would do, said first (JSON {keys,
        /// action, book, group, ticked}): JSON {count, sentence, note, losses, shared, cannot_line, cannot, previews}.
        #[qinvokable]
        fn contacts_batch_plan(self: Pin<&mut Sioul>, asked: &QString) -> QString;

        /// Runs that batch off the window's thread, its progress in `contactsBatch`; "" once started, else why not.
        #[qinvokable]
        fn run_contacts_batch(self: Pin<&mut Sioul>, asked: &QString) -> QString;

        /// The batch running stopped before its next card.
        #[qinvokable]
        fn stop_contacts_batch(self: Pin<&mut Sioul>);

        /// The batches of the last thirty days read again, off the window's thread, into `contactsBatches`.
        #[qinvokable]
        fn read_contacts_batches(self: Pin<&mut Sioul>);

        /// A batch of the last thirty days undone, by its id; "" once started, else why not.
        #[qinvokable]
        fn undo_contacts_batch(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// What merging an address book into another would do, asked first: JSON {sentence, losses, shared, cannot}.
        #[qinvokable]
        fn merge_question(self: &Sioul, from: &QString, into: &QString) -> QString;

        /// "Its groups decide who may reach me" set for an address book ("account/id"); "" done, else why not.
        #[qinvokable]
        fn set_book_groups(self: Pin<&mut Sioul>, place: &QString, on: bool) -> QString;

        /// Contacts ⚙ ▸ Address books, as JSON {books, homes} (`addressbooks::lines`).
        #[qinvokable]
        fn address_books_setup(self: &Sioul) -> QString;

        /// A new address book (JSON {account, name}); "" done, else why not.
        #[qinvokable]
        fn make_address_book(self: Pin<&mut Sioul>, asked: &QString) -> QString;

        /// An address book renamed ("account/id"), with Undo; "" done, else why not.
        #[qinvokable]
        fn rename_address_book(self: Pin<&mut Sioul>, place: &QString, name: &QString) -> QString;

        /// What removing an address book would do, asked first: JSON {act, sentence, count, into, note}.
        #[qinvokable]
        fn address_book_removal(self: &Sioul, place: &QString) -> QString;

        /// An address book removed as `how` says ("empty", "delete", "leave", `move:<place>`); "" done or started, else why not.
        #[qinvokable]
        fn remove_address_book(self: Pin<&mut Sioul>, place: &QString, how: &QString) -> QString;

        /// An address book's sharing read, or changed, the answer `bookShared`.
        #[qinvokable]
        fn read_book_sharing(self: Pin<&mut Sioul>, place: &QString);

        #[qinvokable]
        fn share_book(self: Pin<&mut Sioul>, place: &QString, who: &QString, write: bool);

        #[qinvokable]
        fn unshare_book(self: Pin<&mut Sioul>, place: &QString, sharee: &QString);

        /// A book's cards ({book}) or the cards selected ({keys}) written as one vCard file at `url`; "" done, else why not.
        #[qinvokable]
        fn export_contacts(self: Pin<&mut Sioul>, asked: &QString, url: &QString) -> QString;

        /// A file of contacts (a path) read off the window's thread, its first step in `contactsImport`.
        #[qinvokable]
        fn import_contacts(self: Pin<&mut Sioul>, path: &QString);

        /// The CSV file shown read again with another separator (";", ",", a tab), its columns in `contactsImport`.
        #[qinvokable]
        fn separate_contacts_import(self: Pin<&mut Sioul>, separator: &QString);

        /// The import planned (JSON {fields, book, new_account, new_name, groups, groups_here,
        /// complete, titles, international, keep_as}), its count in `contactsImport`.
        #[qinvokable]
        fn plan_contacts_import(self: Pin<&mut Sioul>, asked: &QString);

        /// The import planned, run as one batch off the window's thread
        /// (`contacts_import_ran` says how it went); "" once asked, else why not.
        #[qinvokable]
        fn run_contacts_import(self: Pin<&mut Sioul>) -> QString;

        /// The import shown set aside, nothing written.
        #[qinvokable]
        fn close_contacts_import(self: Pin<&mut Sioul>);

        /// Looks for duplicates in the contacts, off the window's thread: they come in `duplicates`.
        #[qinvokable]
        fn find_duplicates(self: Pin<&mut Sioul>);

        /// Takes the duplicates off these cards (a JSON list of their files), one
        /// write each; returns what went wrong, else "".
        #[qinvokable]
        fn clean_contacts(self: Pin<&mut Sioul>, keys: &QString) -> QString;

        /// Merges two cards, `lead` keeping its name, the other deleted, its groups taken when
        /// `groups` or when they cross no switch (`duplicates_merge_ask`); returns {"key"} or {"error"}.
        #[qinvokable]
        fn merge_contacts(self: Pin<&mut Sioul>, lead: &QString, other: &QString, groups: bool) -> QString;

        /// What merging two cards would take across a book's switch, asked first: JSON {groups, offer, reach}.
        #[qinvokable]
        fn duplicates_merge_ask(self: Pin<&mut Sioul>, lead: &QString, other: &QString) -> QString;

        /// Two cards are not one person: never offered again; returns what went wrong, else "".
        #[qinvokable]
        fn not_same_contacts(self: Pin<&mut Sioul>, first: &QString, second: &QString) -> QString;

        /// Puts the cards back as they were before what was done (`duplicates`' "done"); returns what went wrong, else "".
        #[qinvokable]
        fn undo_contacts(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// Shows `days` days of the agenda from `from` ("2026-10-05"; empty: today).
        #[qinvokable]
        fn show_days(self: Pin<&mut Sioul>, from: &QString, days: i32, upcoming: bool, comes: bool);

        /// Words searched in the Agenda's Jour, Semaine and Mois: the grid draws the
        /// events holding them all, made again off the window's thread; "" for every one.
        #[qinvokable]
        fn search_days(self: Pin<&mut Sioul>, words: &QString);

        /// The calendars a new event can go into, as JSON.
        #[qinvokable]
        fn calendars(self: &Sioul) -> QString;

        /// The UIDs of the calendar file shown that `calendar` ("account/id")
        /// holds already, as a JSON list: written over, never doubled.
        #[qinvokable]
        fn calendar_file_known(self: &Sioul, calendar: &QString) -> QString;

        /// The calendar file shown recorded into `calendar`, with
        /// `categories` (a JSON list) added to its events: "" when done
        /// (said on the status line), else why not.
        #[qinvokable]
        fn add_calendar_file(self: Pin<&mut Sioul>, calendar: &QString, categories: &QString) -> QString;

        /// The calendar file shown set aside, nothing written; the next one waiting shown.
        #[qinvokable]
        fn close_calendar_file(self: Pin<&mut Sioul>);

        /// An event as its form shows it, as JSON. Not `event`, which would hide QObject::event.
        #[qinvokable]
        fn event_form(self: &Sioul, key: &QString) -> QString;

        /// One field of an event changed from its card, as JSON {field, …}
        /// (`eventwrites::written`), written off the window's thread, in the
        /// order asked; `event_written` says when it ended.
        #[qinvokable]
        fn change_event(self: &Sioul, key: &QString, order: &QString);

        /// Saves the event form (JSON); an empty key makes a new event in `calendar`.
        /// Returns what went wrong, else "".
        #[qinvokable]
        fn save_event(self: Pin<&mut Sioul>, key: &QString, edit: &QString, calendar: &QString) -> QString;

        /// The event form a task would become ("Make it an appointment",
        /// `appointments`): JSON, at its block's time (`start`, `end`, Unix
        /// seconds; 0 for none); {"error"} when it is gone.
        #[qinvokable]
        fn task_as_event(self: &Sioul, uid: &QString, start: f64, end: f64) -> QString;

        /// A task made an appointment: the event form (JSON) saved in
        /// `calendar`, the task and its blocks (`block`, the one opened) taken
        /// out, never both, never neither. Returns what went wrong, else "".
        #[qinvokable]
        fn task_to_event(self: Pin<&mut Sioul>, uid: &QString, block: &QString, edit: &QString, calendar: &QString) -> QString;

        /// What an event cannot keep as a task, in a sentence; "" when everything goes along.
        #[qinvokable]
        fn event_to_task_losses(self: &Sioul, key: &QString) -> QString;

        /// An event made a task ("Make it a task"), its time its block's.
        /// Returns what went wrong, else "".
        #[qinvokable]
        fn event_to_task(self: Pin<&mut Sioul>, key: &QString) -> QString;

        /// An event's reminder before it, the occurrence starting at `start`,
        /// as its details say it: JSON {line, remind, writable} (docs/reminders.md).
        #[qinvokable]
        fn event_reminder(self: &Sioul, key: &QString, start: f64) -> QString;

        /// One time of an event (its file, its start): its notes, organizer
        /// and guests, read when its panel opens, as JSON; "{}" when it is gone.
        #[qinvokable]
        fn event_details(self: &Sioul, key: &QString, start: f64) -> QString;

        /// One time of an event as its card shows it, from its file alone
        /// (`agenda::event_card`); `start` 0: the next time it comes. "{}"
        /// when it is gone or waits for Undo.
        #[qinvokable]
        fn event_card(self: &Sioul, key: &QString, start: f64) -> QString;

        /// A meal's, a nap's or the night's row of a day, for its card
        /// (`health::need_item`): pure reads, no dose record.
        #[qinvokable]
        fn need_item(self: &Sioul, date: &QString, key: &QString) -> QString;

        /// The doses of a day other than today, for their card
        /// (`health::dose_day`): the health file alone, plainly; "{}" for
        /// today, whose doses come from the Health job (`dose_cards`).
        #[qinvokable]
        fn dose_day(self: &Sioul, date: &QString) -> QString;

        /// A date asked's act from its card (DatedCard.qml) or the Projects
        /// page's « Payée », made by the forms' thread, never the window's
        /// (`dated::act`): "letter-task", "letter-event" {id}, "letter-done"
        /// {id, project}, "plan-renewal" {id}, "invoice-paid" {number, paid},
        /// "refilled" {id}. Told by `thing_written` with `token`, the answer
        /// {kind "dated", act, key, problem} ("" when done).
        #[qinvokable]
        fn dated_act(self: &Sioul, token: &QString, act: &QString, json: &QString);

        /// An act of the Clients page (`clientsview::act`: a description, a note, a row, an
        /// attachment, archive, erase, export, the templates), made by the forms' thread and told
        /// by `thing_written` with its token.
        #[qinvokable]
        fn client_act(self: &Sioul, token: &QString, act: &QString, json: &QString);

        /// A change an agent made, undone from the list in Settings ▸ AI agents, by its
        /// `{at, line}` (`agents::undo_listed`), made by the forms' thread and told by
        /// `thing_written` with its token.
        #[qinvokable]
        fn agent_undo(self: &Sioul, token: &QString, json: &QString);

        /// An appointment as part F says it, for its card (`agenda::appointment_card`):
        /// when to leave, what prepares it, Before and Bring. Reads only.
        #[qinvokable]
        fn appointment_view(self: &Sioul, key: &QString, start: f64) -> QString;

        /// The message that brought a meeting's invitation, while it is in
        /// your mail (`pim::invitation_of`): its file, for Answer…; "" for none.
        #[qinvokable]
        fn invitation_of(self: &Sioul, key: &QString) -> QString;

        /// A letter's dates put right in its own small form (`dated::letter_dates`);
        /// returns what went wrong, else "".
        #[qinvokable]
        fn letter_dates(self: Pin<&mut Sioul>, id: &QString, edit: &QString) -> QString;

        /// What a task's card offers to choose from, wherever it opens
        /// (`work::task_choices`): projects, kinds, categories.
        #[qinvokable]
        fn task_card_choices(self: &Sioul) -> QString;

        /// Today laid again from now with what the plan as last made kept
        /// (`work::relay_today`): while the agenda shows today, at each five
        /// minutes' turn of the window's clock.
        #[qinvokable]
        fn relay_today(self: Pin<&mut Sioul>);

        /// What the agenda's Day and Week show on this device ("Show"), as
        /// JSON: `{steps, needs, doses, calendars_hidden}` (`agenda::view`).
        #[qinvokable]
        fn agenda_view(self: &Sioul) -> QString;

        /// Show changed, on this device alone; returns what went wrong, else "".
        #[qinvokable]
        fn set_agenda_view(self: Pin<&mut Sioul>, view: &QString) -> QString;

        /// The Day's and the Week's steps: the areas ticked ("work+leisure", "" for none),
        /// kept on this device until changed (`agenda::set_step_areas`); "everything" and
        /// "as the hours say" below. Each returns what went wrong, else "".
        #[qinvokable]
        fn tick_step_areas(self: Pin<&mut Sioul>, areas: &QString) -> QString;

        #[qinvokable]
        fn step_areas_everything(self: Pin<&mut Sioul>) -> QString;

        #[qinvokable]
        fn step_areas_as_hours(self: Pin<&mut Sioul>) -> QString;

        /// « Temps libre commun » (the Day and the Week): the people ticked
        /// (`ids`, a JSON list: `person:<id>`, `card:<UID>`) and colours chosen
        /// (`colours`, a JSON object id → "#rrggbb", those named alone), kept on
        /// this device, written on a thread of its own; the agenda read again.
        #[qinvokable]
        fn set_together(self: Pin<&mut Sioul>, ids: &QString, colours: &QString);

        /// Whose the agenda at `place` is, chosen in its menu (« À qui il est »): `owner`
        /// « me », « program », "" for its server's word, `sioul:person/<id>`, or a contact
        /// (`sioul:contact/<UID>`, or its address or name as typed). Written on a thread of
        /// its own with the contact's card, said with Undo, or what went wrong said in the
        /// status line (`together::choose_owner`).
        #[qinvokable]
        fn set_agenda_owner(self: Pin<&mut Sioul>, place: &QString, owner: &QString);

        /// An agenda's « Roulement » saved and laid (custody phase 1,
        /// `rotations::save`): {rotation, preset}; returns what does not fit,
        /// else "" (written on a thread of its own, said with Undo).
        #[qinvokable]
        fn save_rotation(self: Pin<&mut Sioul>, json: &QString) -> QString;

        /// A turn given to the holder at `holder`, as agreed already, with Undo
        /// (`rotations::change_turn`), on a thread of its own.
        #[qinvokable]
        fn change_turn(self: Pin<&mut Sioul>, key: &QString, holder: i32);

        /// The agenda filter: the agendas `ids` (a JSON list of places) turned
        /// on or off by hand, until work's hours change (`agenda::turn`);
        /// returns what went wrong, else "".
        #[qinvokable]
        fn turn_agendas(self: Pin<&mut Sioul>, ids: &QString, on: bool) -> QString;

        /// Several tasks or events (JSON [{thing, key, uid}]) changed in one
        /// act with Undo (`batch::apply`): `asked` JSON {project, kind,
        /// category, date, status, list, delete}; JSON {said, left: [{title,
        /// why}], error}: what it left out and why (a meeting with others…).
        #[qinvokable]
        fn change_things(self: Pin<&mut Sioul>, things: &QString, asked: &QString) -> QString;

        /// The same from a full list of tasks, which the hours never shape
        /// (`agenda::turn_by_hand`); returns what went wrong, else "".
        #[qinvokable]
        fn turn_agendas_by_hand(self: Pin<&mut Sioul>, ids: &QString, on: bool) -> QString;

        /// "As the hours say": the filter's word taken back.
        #[qinvokable]
        fn agendas_as_hours(self: Pin<&mut Sioul>) -> QString;

        /// An agenda kept hidden on this device for good ("Keep hidden"), or
        /// shown again ("Show again"), by its place (`agenda::keep_hidden`);
        /// returns what went wrong, else "".
        #[qinvokable]
        fn keep_agenda_hidden(self: Pin<&mut Sioul>, id: &QString, hidden: bool) -> QString;

        /// Who takes a child's event or task (several agendas, part 3,
        /// `children::take`): "me", "other", "accept", "decline" or "later";
        /// `start` the time of a repeating event, 0 its series. Said with
        /// Undo; returns what went wrong, else "".
        #[qinvokable]
        fn take_child(self: Pin<&mut Sioul>, key: &QString, start: f64, who: &QString) -> QString;

        /// A child's event's or task's kind ("dentist"; "" none), on its series; returns what went wrong, else "".
        #[qinvokable]
        fn set_child_kind(self: Pin<&mut Sioul>, key: &QString, kind: &QString) -> QString;

        /// The questions about children's events due now, as JSON (`children::questions`):
        /// what the Agenda shows under its head line, and the Porch may list.
        #[qinvokable]
        fn holder_questions(self: &Sioul) -> QString;

        /// Who usually takes a kind of a child agenda's events: "me", "other", "" each asked.
        #[qinvokable]
        fn set_standing_holder(self: Pin<&mut Sioul>, id: &QString, kind: &QString, who: &QString) -> QString;

        /// Where your stand-ins of a kind go (an agenda's place; "" your personal agenda).
        #[qinvokable]
        fn set_stand_in_agenda(self: Pin<&mut Sioul>, kind: &QString, place: &QString) -> QString;

        /// Follow-up tasks after the dentist's and check-ups, on or off.
        #[qinvokable]
        fn set_follow_ups(self: Pin<&mut Sioul>, on: bool) -> QString;

        /// An agenda made or subscribed to from its form, by the forms' thread, never the
        /// window's: "new" (part 5, `servers::make`: JSON {account, name, colour, events, tasks,
        /// owner, area, reaches}; answers {place, problem}), "subscribe" (a calendar by
        /// its web address, `subscriptions::subscribe`: JSON {url, name, holidays, days_off,
        /// after_class, id, owner, area}; answers {id, problem}). Told by `thing_written`
        /// with `token`, the answer with {kind "agenda", act}.
        #[qinvokable]
        fn agenda_act(self: &Sioul, token: &QString, act: &QString, json: &QString);

        /// An agenda renamed, or recoloured ("#rrggbb"), sent by the next sync; what went wrong, else "".
        #[qinvokable]
        fn rename_agenda(self: Pin<&mut Sioul>, id: &QString, name: &QString) -> QString;

        #[qinvokable]
        fn recolour_agenda(self: Pin<&mut Sioul>, id: &QString, colour: &QString) -> QString;

        /// What removing an agenda or a task list would do, asked first (`servers::removal`):
        /// JSON {act, sentence, note, held, into, blocked, copy, devices}. The window asks it
        /// off its thread (`ask`'s "agenda-removal"); this is the stand-ins' and the tests'.
        #[qinvokable]
        fn agenda_removal(self: &Sioul, id: &QString) -> QString;

        /// An agenda or a task list removed as `how` says (`servers::remove`): "" or
        /// "delete", with what it holds; `move:<place>`, its items moved there first.
        /// Done in a thread, said on the status line; what went wrong before it started, else "".
        #[qinvokable]
        fn remove_agenda_as(self: Pin<&mut Sioul>, id: &QString, how: &QString) -> QString;

        /// The copies set aside by removals, and where each may be put back (`servers::copies`):
        /// JSON {copies, into}. The window asks it off its thread (`ask`'s "removed-copies").
        #[qinvokable]
        fn removed_copies(self: &Sioul) -> QString;

        /// A copy's items put back into a calendar or a list, by its place; said on the status line.
        #[qinvokable]
        fn put_back_copy(self: Pin<&mut Sioul>, file: &QString, into: &QString) -> QString;

        /// What did not reach its server, item by item (`refused::log_json`): all (""), an
        /// account's (`<account>`), or one calendar's or list's (`<account>/<id>`). JSON lines.
        #[qinvokable]
        fn refused_log(self: &Sioul, filter: &QString) -> QString;

        /// One line of that log, by its key (`refused::entry_json`); "{}" once it left.
        #[qinvokable]
        fn refused_entry(self: &Sioul, key: &QString) -> QString;

        /// An item's line, by its file or its address (`sioul:task/<UID>`); "" when it has none.
        #[qinvokable]
        fn refused_of(self: &Sioul, item: &QString) -> QString;

        /// A way out taken for a line (`refused::act`): "" once done, said on the status
        /// line with Undo where one exists; else what went wrong.
        #[qinvokable]
        fn refused_act(self: Pin<&mut Sioul>, key: &QString, way: &QString, arg: &QString) -> QString;

        /// A copy written in clear where a "Save" dialog answered `url`; what went wrong, else "".
        #[qinvokable]
        fn save_removed_copy(self: Pin<&mut Sioul>, file: &QString, url: &QString) -> QString;

        /// A copy taken away; what went wrong, else "".
        #[qinvokable]
        fn forget_removed_copy(self: Pin<&mut Sioul>, file: &QString) -> QString;

        /// An agenda's sharing read, or changed ("read", "write", "busy" for `access`), the answer `agendaShared`.
        #[qinvokable]
        fn read_agenda_sharing(self: Pin<&mut Sioul>, id: &QString);

        #[qinvokable]
        fn share_agenda(self: Pin<&mut Sioul>, id: &QString, who: &QString, access: &QString);

        #[qinvokable]
        fn unshare_agenda(self: Pin<&mut Sioul>, id: &QString, sharee: &QString);

        #[qinvokable]
        fn agenda_link(self: Pin<&mut Sioul>, id: &QString, on: bool);

        /// Your availabilities, Agenda ⚙ ▸ Your availability (JSON {head, items, agendas, accounts}).
        #[qinvokable]
        fn availability(self: &Sioul) -> QString;

        /// An availability shared once more (JSON {id | name, agendas, words; audience, who, way, account, link}); what went wrong, else "".
        #[qinvokable]
        fn share_availability(self: Pin<&mut Sioul>, text: &QString) -> QString;

        /// One share stopped (JSON {id, way, account, who}), with Undo; what went wrong, else "".
        #[qinvokable]
        fn stop_availability(self: Pin<&mut Sioul>, text: &QString) -> QString;

        /// The ways Sioul would share with an audience, best first (JSON {id | agendas, words; audience, who} → {choices, problem}).
        #[qinvokable]
        fn availability_ways(self: &Sioul, text: &QString) -> QString;

        /// An availability's name, agendas and words written (JSON {id?, name, agendas, words,
        /// not_busy, horizon, for_you}) by the settings' writer, off the window's thread:
        /// `agenda_shared("availability-saved", {token, id, problem})` tells it.
        #[qinvokable]
        fn save_availability(self: Pin<&mut Sioul>, token: &QString, text: &QString);

        /// Your working hours told to an account's server, or no longer; what went wrong, else "".
        #[qinvokable]
        fn availability_hours(self: Pin<&mut Sioul>, account: &QString, on: bool) -> QString;

        /// A named set of agendas chosen in the filter (part 4): its agendas
        /// shown, the others left out, until work's hours change.
        #[qinvokable]
        fn use_agenda_set(self: Pin<&mut Sioul>, name: &QString) -> QString;

        /// A named set kept: `agendas` a JSON list of places ("" or "null" takes the set out),
        /// `times` a JSON list of "work", "admin", "leisure" that bring it by themselves.
        #[qinvokable]
        fn keep_agenda_set(self: Pin<&mut Sioul>, name: &QString, agendas: &QString, times: &QString) -> QString;

        /// Who does what, a week of the children's agendas (part 4, `children::who_does_what`):
        /// `from` a day of the week ("" this one), `child` one child's agenda ("" all), `mine` what you take alone.
        #[qinvokable]
        fn who_does_what(self: &Sioul, from: &QString, child: &QString, mine: bool) -> QString;

        /// Months between a kind's events, for its follow-up: 0 none, below 0 the kind's own.
        #[qinvokable]
        fn set_rhythm(self: Pin<&mut Sioul>, kind: &QString, months: i32) -> QString;

        /// Agenda ⚙'s blocks (`agenda::setup`): each agenda with what it is,
        /// and the matrix of conflicts, as JSON.
        #[qinvokable]
        fn agendas_setup(self: &Sioul) -> QString;

        /// One field of a subscribed calendar ("url", "name", "holidays",
        /// "days_off", "after_class", "colour"); returns what went wrong, else "".
        #[qinvokable]
        fn set_subscription_field(self: Pin<&mut Sioul>, id: &QString, field: &QString, value: &QString) -> QString;

        /// "Refresh now" on a subscribed calendar's line: read apart, said in the status line.
        #[qinvokable]
        fn refresh_subscription(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// A subscribed calendar stopped, on every device; returns what went wrong, else "".
        #[qinvokable]
        fn stop_subscription(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// Settings ▸ Hours ▸ Vacations and holidays: the calendars of holidays, as JSON.
        #[qinvokable]
        fn holidays_calendars(self: &Sioul) -> QString;

        /// What a series may pause during, for the event form: my vacations,
        /// public holidays, each school-holidays calendar, as JSON (`series::sources`).
        #[qinvokable]
        fn pause_sources(self: &Sioul) -> QString;

        /// One field of an agenda's settings ("whose", "name", "area",
        /// "reaches", "access"; "" back to the default); returns what went
        /// wrong, else "".
        #[qinvokable]
        fn set_agenda_field(self: Pin<&mut Sioul>, id: &QString, field: &QString, value: &QString) -> QString;

        /// An agenda's "Counts as busy time" turned (`busytime::set`): kept where
        /// it is kept, and on its server where it keeps the mark; returns what
        /// went wrong, else "".
        #[qinvokable]
        fn set_agenda_busy(self: Pin<&mut Sioul>, id: &QString, counts: bool) -> QString;

        /// A pair of the matrix of conflicts ticked or not; returns what went wrong, else "".
        #[qinvokable]
        fn set_agendas_compared(self: Pin<&mut Sioul>, a: &QString, b: &QString, ticked: bool) -> QString;

        /// A conflict notice answered, "keep" (both, set aside), "move" (your
        /// own event's file to open in its form) or "ask" (the child's event
        /// you take, of the two, asked of the other parent: part 3): JSON
        /// {problem, open} (`pim::answer_conflict`). The notices themselves
        /// are the `overlaps` property, for the Porch.
        #[qinvokable]
        fn answer_conflict(self: Pin<&mut Sioul>, key: &QString, answer: &QString) -> QString;

        /// An act whose answer the window waits for, made by the Porch's and the mailbox's acts'
        /// worker (`Shared::mail_acts`), never on the window's thread (`act_off_made`): "conflict"
        /// {key, answer} (`answer_conflict`'s JSON), "aside" {keys} ({problem}: `set_overlap_aside`),
        /// "spam-card" {again} ({said}: `spam_card_away`), "bring-back" {uid} (`bring_back`'s JSON),
        /// "batch" {things, asked} (`change_things`' JSON), "phone-messages" {verb, args} (the
        /// phone's tab « Par application »: `phonemsgs::call`'s "setup", "set", "part"; the Porch's
        /// "reply", "take-back", "block"), "texts" {verb, args} (`texts::call`: the Porch's "send",
        /// "again", what the Texts page writes or opens), "letters-folder" ({folder}),
        /// "sender-card" {verb: "find"|"search", …} (`sendercard::call`),
        /// "written-kit" {verb, …} (`writtenkit::call`), "letter-envelopes" {verb, …} (`writing::envelopes`), "hand-over" {verb, …} (`handover::call`),
        /// "health-professional" {prescription} (`health_for_professional`'s JSON), "task-read"
        /// {uid} (`task`'s), "felt" {uid, felt} ({problem}: `set_felt`), "invoice-again" {number}
        /// (`invoice_again`'s JSON), "smime-forget" {fingerprint} ({problem}). A file chosen in a dialog is read on a
        /// thread of its own (`chosen_act_made`; a phone's document copied first, `chosen::take`):
        /// "pgp-import" {url, passphrase} ({problem}), "smime-import" {url, password, answer: ""|"own"|"authority"} ({problem, ask, authorities, own}), "letters-add" {files} ({said}),
        /// "letters-link" {files} (`letters_link`'s JSON),
        /// "letter-look" {id, source, url, pages} (`writing::look`'s JSON), "letter-attach"
        /// {id, source, items: [{url, options}]} ({source, error}, `writing::attach` in turn),
        /// "bank-import" {file, account} ({ok, said}). Answered by `acted_off(token, answer)`;
        /// ActsOff.qml asks it.
        #[qinvokable]
        fn act_off(self: Pin<&mut Sioul>, token: &QString, act: &QString, json: &QString);

        /// The choices of an event's reminder before it, JSON [{value, label}];
        /// `current` among them when it is another time.
        #[qinvokable]
        fn reminder_choices(self: &Sioul, current: &QString) -> QString;

        /// The chips of the line « Rappel » for the further reminders set by
        /// hand (`current`, JSON) and what « + » offers (`remind::own_choices`);
        /// `leave`: the thing has a time to leave. As JSON.
        #[qinvokable]
        fn own_reminder_choices(self: &Sioul, current: &QString, leave: bool) -> QString;

        /// An event's own reminder changed for every time it comes ("" as
        /// usual, "none", "15"); returns what went wrong, else "".
        #[qinvokable]
        fn set_event_reminder(self: Pin<&mut Sioul>, key: &QString, value: &QString) -> QString;

        /// An event marked busy or free from its card (`pim::set_event_busy`):
        /// what went wrong, else "".
        #[qinvokable]
        fn set_event_busy(self: Pin<&mut Sioul>, key: &QString, busy: bool, rid: &QString) -> QString;

        /// Deletes an event, or only the occurrence starting at `start`, after ten
        /// seconds to undo; never a meeting with others nor one of a calendar
        /// you only read. Returns what went wrong, else "".
        #[qinvokable]
        fn delete_event(self: Pin<&mut Sioul>, key: &QString, start: f64, only_this: bool) -> QString;

        /// An event dragged: its occurrence starting at `start` now from
        /// `new_start` to `new_end` (Unix seconds), that time alone or every
        /// time; "Undo" offered. Returns what went wrong, else "".
        #[qinvokable]
        fn move_event(self: Pin<&mut Sioul>, key: &QString, start: f64, new_start: f64, new_end: f64, only_this: bool) -> QString;

        /// Addresses from the contacts for what is typed in an address field, as JSON.
        #[qinvokable]
        fn completions(self: &Sioul, typed: &QString) -> QString;

        /// The guests the event form's "Invite…" field suggests for what is
        /// typed: the address books', then Your people's, as JSON; on this device.
        #[qinvokable]
        fn guest_completions(self: &Sioul, typed: &QString) -> QString;

        /// What saving the event form would tell its guests, said before it
        /// is asked (`{"ask": …}`, "" for nobody); nothing written.
        #[qinvokable]
        fn invite_said(self: &Sioul, key: &QString, edit: &QString, calendar: &QString) -> QString;

        /// What giving a meeting you organize this status would tell its
        /// guests, said before it is asked (`{"ask": …}`, "" for nobody;
        /// `{"error": …}` when refused); nothing written.
        #[qinvokable]
        fn status_said(self: &Sioul, key: &QString, status: &QString) -> QString;

        /// The status line's answer for `status` asked (`unreadable_answer`): a
        /// writer's refusal of a file that does not read is answered waiting at
        /// once, then composed off the window's thread, since whether the
        /// sharing carries the file reads the configuration
        /// (`pim::unreadable_answer`); any other line, "" at once.
        #[qinvokable]
        fn ask_unreadable(self: Pin<&mut Sioul>, status: &QString);

        /// « Set it aside »: the file the status line's refusal names moved
        /// aside whole, off the window's thread; the line then says where it
        /// went (`pim::set_aside_unreadable`).
        #[qinvokable]
        fn set_aside_unreadable(self: Pin<&mut Sioul>, status: &QString);

        /// What deleting a meeting you organize, or that one time of it,
        /// would tell its guests, said before it is asked, as `status_said`.
        #[qinvokable]
        fn delete_said(self: &Sioul, key: &QString, start: f64, only_this: bool) -> QString;

        /// What a meeting you organize says of its invitation on its card: JSON
        /// {line, act}, act "accounts" (it waits for an account), "send-now"
        /// (made before Sioul sent invitations), or "" (`outbox::card_line`).
        #[qinvokable]
        fn invitation_line(self: &Sioul, key: &QString) -> QString;

        /// The button of a meeting's invitation line, by its `act` ("send-now",
        /// "send-by-mail", "send-again": `pim::invitation_act`): the line said.
        #[qinvokable]
        fn invitation_act(self: Pin<&mut Sioul>, key: &QString, act: &QString) -> QString;

        /// Answers an invitation: "accepted", "tentative", "declined"; "add" or "remove" for events sent without a question.
        #[qinvokable]
        fn answer_invitation(self: Pin<&mut Sioul>, key: &QString, answer: &QString);

        /// How far back mail and the agenda reach, in weeks; 0 for everything.
        #[qinvokable]
        fn history_weeks(self: &Sioul) -> i32;

        /// The hour the day and week planning open on.
        #[qinvokable]
        fn day_start(self: &Sioul) -> i32;

        /// Sets how far back mail and the agenda reach; the older mail comes at the next fetch.
        #[qinvokable]
        fn set_history(self: Pin<&mut Sioul>, weeks: i32);

        /// Adds a contacts-and-calendars account (CardDAV, CalDAV); the server address may be empty.
        #[qinvokable]
        fn add_dav(self: Pin<&mut Sioul>, address: &QString, url: &QString, login: &QString, password: &QString);

        /// Adds a Google account with your OAuth client: Google's page opens in
        /// the browser, Sioul waits for its answer. `again`: an account's id, signed in again.
        #[qinvokable]
        fn add_google(self: Pin<&mut Sioul>, address: &QString, client_id: &QString, client_secret: &QString, again: &QString);

        /// Stops waiting for Google's page.
        #[qinvokable]
        fn cancel_google(self: Pin<&mut Sioul>);

        /// Adds an address's Google mail signed in on Google's page, with a
        /// key of your own (given, else kept on this device), or signs its
        /// account in again (`again`: its id). IMAP and SMTP then take an
        /// access token (XOAUTH2): no password (docs/google.md, "Mail").
        #[qinvokable]
        fn add_google_mail(self: Pin<&mut Sioul>, address: &QString, client_id: &QString, client_secret: &QString, again: &QString);

        /// Adds an address's Microsoft mail signed in on Microsoft's page, or
        /// signs its account in again (`again`: its id). `kind`: what
        /// discovery found ("personal", "work", "unknown"); `client_id` and
        /// `tenant`: an application of your own, else the one kept here, else
        /// Sioul's. IMAP and SMTP then take an access token: no password
        /// (docs/microsoft.md).
        #[qinvokable]
        fn add_microsoft_mail(self: Pin<&mut Sioul>, address: &QString, kind: &QString, client_id: &QString, tenant: &QString, again: &QString);

        /// Stops waiting for Microsoft's page.
        #[qinvokable]
        fn cancel_microsoft(self: Pin<&mut Sioul>);

        /// Your answer to `microsoft_question`: Yes keeps the mailbox of the
        /// login Microsoft's page signed in for the address given; No keeps nothing.
        #[qinvokable]
        fn answer_microsoft(self: Pin<&mut Sioul>, yes: bool);

        /// Whether this build carries Sioul's own Microsoft application: then none of your own is needed.
        #[qinvokable]
        fn microsoft_built_in(self: &Sioul) -> bool;

        /// What an organisation's administrator does, once, for Sioul to read
        /// a work or school mailbox, with the link that approves the
        /// application whose id is typed in the form; "" while it is not one.
        /// (For the application kept here or Sioul's, discovery says it: FoundView.)
        #[qinvokable]
        fn microsoft_admin_text(self: &Sioul, address: &QString, client_id: &QString) -> QString;

        /// Your OpenPGP keys and others', as JSON.
        #[qinvokable]
        fn pgp_keys(self: &Sioul) -> QString;

        /// Makes a key for one of your addresses.
        #[qinvokable]
        fn pgp_generate(self: Pin<&mut Sioul>, address: &QString);

        /// Saves a public key into the downloads folder.
        #[qinvokable]
        fn pgp_export(self: Pin<&mut Sioul>, fingerprint: &QString);

        /// Saves a copy of the revocation certificate of a key made here into the downloads folder.
        #[qinvokable]
        fn pgp_save_revocation(self: Pin<&mut Sioul>, fingerprint: &QString);

        /// Removes a key; yours are kept aside, never deleted.
        #[qinvokable]
        fn pgp_remove(self: Pin<&mut Sioul>, fingerprint: &QString);

        /// Looks up the keys a draft's recipients miss (their domain, then keys.openpgp.org).
        #[qinvokable]
        fn pgp_lookup(self: Pin<&mut Sioul>, draft: &QString);


        /// Signs a draft with your security key, then sends it after ten
        /// seconds to undo; `pin` as typed, or "" for the one held. What the
        /// band shows comes in `security_key_changed`, for the draft's id.
        #[qinvokable]
        fn sign_and_send(self: Pin<&mut Sioul>, id: &QString, pin: &QString);

        /// "Open with your security key": `pin` as typed, or "" for the one
        /// held. What the band shows comes in `security_key_changed`, for the message's key.
        #[qinvokable]
        fn open_with_security_key(self: Pin<&mut Sioul>, key: &QString, pin: &QString);

        /// "Not now": the band stops waiting for the security key.
        #[qinvokable]
        fn security_key_not_now(self: Pin<&mut Sioul>, context: &QString);

        /// "Open NFC settings", on a phone whose NFC is off.
        #[qinvokable]
        fn open_nfc_settings(self: Pin<&mut Sioul>);

        /// "Let GnuPG release it": GnuPG's smart card daemon stopped. JSON {line, done}.
        #[qinvokable]
        fn let_gnupg_release(self: Pin<&mut Sioul>) -> QString;

        /// Your security keys, as JSON, for Accounts ▸ Encryption.
        #[qinvokable]
        fn security_keys(self: &Sioul) -> QString;

        /// "Use a security key": reads the key plugged in, without its PIN.
        #[qinvokable]
        fn read_security_key(self: Pin<&mut Sioul>);

        /// "Look for it", "Look for a newer version": the key's certificate,
        /// looked up now that you asked; `ident` empty for the key just read.
        #[qinvokable]
        fn find_security_key_certificate(self: Pin<&mut Sioul>, ident: &QString);

        /// "Import a file…": the key's certificate from a file (`file://`).
        #[qinvokable]
        fn import_security_key_certificate(self: Pin<&mut Sioul>, ident: &QString, url: &QString);

        /// "Import from GnuPG": the key's certificate as your GnuPG keeps it;
        /// `ident` empty for the key just read.
        #[qinvokable]
        fn import_security_key_from_gnupg(self: Pin<&mut Sioul>, ident: &QString);

        /// "Renew for two years": GnuPG renews the key, its pinentry asking the PIN.
        #[qinvokable]
        fn renew_security_key(self: Pin<&mut Sioul>, ident: &QString);

        /// "Send it to keys.openpgp.org", pressed once its sentence was read.
        #[qinvokable]
        fn send_security_key_to_keys_openpgp(self: Pin<&mut Sioul>, ident: &QString);

        /// "Forget the PIN now".
        #[qinvokable]
        fn forget_security_key_pin(self: Pin<&mut Sioul>);

        /// "Stop using this security key".
        #[qinvokable]
        fn stop_using_security_key(self: Pin<&mut Sioul>, ident: &QString);

        /// The words searched in Tasks' full views (Liste, Tableau, Gantt); never kept.
        #[qinvokable]
        fn search_tasks_in_view(self: Pin<&mut Sioul>, words: &QString);

        /// The rarer criteria of Tasks' head, as JSON {kind, from, to, dated}
        /// (`taskhead::Criteria`); the kind kept for next time. Its other filters and its
        /// order are the view's display (`set_view_display`, "tasks").
        #[qinvokable]
        fn set_task_criteria(self: Pin<&mut Sioul>, criteria: &QString);

        /// A task with steps opened in List, Board and the Gantt (`open`), or folded again. Kept for next time.
        #[qinvokable]
        fn fold_task(self: Pin<&mut Sioul>, uid: &QString, open: bool);

        /// Asleep, Now chooses among every task all the same ("Show anyway" on its cover), until the page is left.
        #[qinvokable]
        fn show_tasks_anyway(self: Pin<&mut Sioul>, on: bool);

        /// The Tasks page was left: the tasks made there follow the hours again.
        #[qinvokable]
        fn forget_new_tasks(self: Pin<&mut Sioul>);

        /// One task in full, with its steps and what it is tied to, as JSON.
        #[qinvokable]
        fn task(self: &Sioul, uid: &QString) -> QString;

        /// The form of a task not made yet, as `task` gives one (without a card):
        /// blank, or what Add ▾ makes from `from` (a message's `key`, an
        /// occurrence's `start`); in `list`, else the usual list. Nothing is
        /// written: `save_task` with an empty UID makes it. Or {"error"}.
        #[qinvokable]
        fn new_task_form(self: &Sioul, from: &QString, key: &QString, start: f64, list: &QString) -> QString;

        /// Today's turn told by the card's pills (TODO 15g): `what` "meaning"
        /// ("care", "chore", "") or "length" ("long", "short", ""), written
        /// off the window's thread (`taskwrites::turn`).
        #[qinvokable]
        fn set_task_turn(self: Pin<&mut Sioul>, uid: &QString, what: &QString, value: &QString);

        /// The routines the new-task line offers for what is typed, two letters at
        /// least, the five used most first (TODO 15z; chores-routines R6):
        /// [{uid, title}], as JSON; no file read.
        #[qinvokable]
        fn templates(self: &Sioul, typed: &QString) -> QString;

        /// A routine Sioul offers taken (« Proposées » ▸ « Ajouter », R5): its
        /// task and its steps written off the window's thread, said with Undo.
        #[qinvokable]
        fn take_routine(self: Pin<&mut Sioul>, id: &QString);

        /// What « Prévoir… » would do of a routine, done by the evening of `by`
        /// ("" no limit): JSON, `runs::Preview`. Reads no file.
        #[qinvokable]
        fn run_preview(self: &Sioul, uid: &QString, by: &QString) -> QString;

        /// « Étaler »: the routines never done that fall together spread over
        /// their rhythms, off the window's thread, said with Undo.
        #[qinvokable]
        fn spread_routines(self: Pin<&mut Sioul>);

        /// The form « Collectes » (JSON, `bins::Form`): what it lacks, in
        /// words, at once; else "" and the bins set up off the window's thread.
        #[qinvokable]
        fn make_bins(self: Pin<&mut Sioul>, form: &QString) -> QString;

        /// Saves the task form (JSON); an empty UID makes a new task in `list`.
        /// Returns {"uid": …} or {"error": …}.
        #[qinvokable]
        fn save_task(self: Pin<&mut Sioul>, uid: &QString, edit: &QString, list: &QString) -> QString;

        /// What a typed line says (its chips), before it becomes a task, as JSON.
        #[qinvokable]
        fn capture(self: &Sioul, line: &QString) -> QString;

        /// The places a word after « @ » names (`capture::places_named`), from
        /// what is loaded: [{typed, name, address, place}], as JSON.
        #[qinvokable]
        fn places_named(self: &Sioul, word: &QString, event: bool) -> QString;

        /// A step of `parent` from a typed line, in its list. Returns {"uid"} or {"error"}.
        #[qinvokable]
        fn add_step(self: Pin<&mut Sioul>, line: &QString, parent: &QString) -> QString;

        /// "completed", "in-process", "needs-action", "cancelled", written on the
        /// task's own line off the window's thread (`taskwrites`): what it changed
        /// is said on the status line, what failed on the task (`task_saves`).
        /// Returns "", or, when another tick of the task is still on its way, the line that
        /// says so (also put on the status line): a second click is not a second order.
        #[qinvokable]
        fn set_task_status(self: Pin<&mut Sioul>, uid: &QString, status: &QString) -> QString;

        /// The form's fields of a task made (JSON, with `read`), saved on its line
        /// off the window's thread; what failed is said on the task (`task_saves`).
        #[qinvokable]
        fn save_task_apart(self: Pin<&mut Sioul>, uid: &QString, edit: &QString);

        /// A date asked its start would make refused, in words ("" when none):
        /// the form says it at once, before anything is written.
        #[qinvokable]
        fn task_dates_refusal(self: &Sioul, start: &QString, due: &QString) -> QString;

        /// A new task from its form, in `list`: refused at once when it cannot
        /// be made ({"error"}), else its UID at once ({"uid"}), written on its line.
        #[qinvokable]
        fn make_task(self: Pin<&mut Sioul>, edit: &QString, list: &QString) -> QString;

        /// What failed on a task's line, asked again; or set aside, the task as its file says.
        #[qinvokable]
        fn retry_task_save(self: Pin<&mut Sioul>, uid: &QString);

        #[qinvokable]
        fn set_aside_task_save(self: Pin<&mut Sioul>, uid: &QString);

        /// How a task was, felt: today's rating ({cognitive, emotional, anxiety,
        /// body, gain}, null for unsaid), written alone; returns what went wrong, else "".
        #[qinvokable]
        fn set_felt(self: Pin<&mut Sioul>, uid: &QString, felt: &QString) -> QString;

        /// A line of a task that gathers ticked by the person (« I got the
        /// rest »: their word grows by what is missing, counted as bought),
        /// or unticked; written off the window's thread; returns "" at once.
        #[qinvokable]
        fn tick_need(self: Pin<&mut Sioul>, uid: &QString, name: &QString, on: bool) -> QString;

        /// « Préparer ce qu'il faut »: « Les courses » (`what` "shopping") or
        /// « La liste à emporter » ("bring") for the things `uris` (a JSON list
        /// of addresses); made off the window's thread, said with Undo.
        #[qinvokable]
        fn prepare_supplies(self: Pin<&mut Sioul>, uris: &QString, what: &QString) -> QString;

        /// « Préparer ce qu'il faut » from its sheet: `order` as JSON {for, what,
        /// guests, list} (`work::prepare_supplies_as`); off the window's thread,
        /// said with Undo. Returns "" at once.
        #[qinvokable]
        fn prepare_supplies_as(self: Pin<&mut Sioul>, order: &QString) -> QString;

        /// A sum to pay as typed (« 2,10 € bus ») read as JSON (`pay::Pay`); "" when it says no sum.
        #[qinvokable]
        fn pay_typed(self: &Sioul, text: &QString) -> QString;

        /// A sum to pay (JSON, `pay::Pay`) as its line shows it; "" for none.
        #[qinvokable]
        fn pay_text(self: &Sioul, pay: &QString) -> QString;

        /// The task waits for `other`, or no longer; with `gap_minutes`, or
        /// `gap_months` calendar months (which win when given), that long after
        /// `other` is done (`work::set_waits`); at most `at_most_minutes` (0:
        /// unsaid), and what happens at its end, `at_end` ("tell", "ring",
        /// "quiet", TODO 15at.1). Returns what went wrong, else "".
        #[qinvokable]
        fn set_waits(self: Pin<&mut Sioul>, uid: &QString, other: &QString, wait: bool, gap_minutes: i32, gap_months: i32, at_most_minutes: i32, at_end: &QString) -> QString;

        /// « Libère » on task `uid`'s card: `other` waits for it (`frees`), or no
        /// longer, as `set_waits` of `other` for `uid`, on `uid`'s own line: a
        /// refusal shows under the card that asked. Returns what is refused at
        /// once (from memory), else "".
        #[qinvokable]
        fn set_frees(self: Pin<&mut Sioul>, uid: &QString, other: &QString, frees: bool, gap_minutes: i32, gap_months: i32, at_most_minutes: i32, at_end: &QString) -> QString;

        /// "Not now": a task back after the day's other steps, offered again later today.
        #[qinvokable]
        fn not_now(self: Pin<&mut Sioul>, uid: &QString);

        /// "Not today": a task and its stream put off until tomorrow.
        #[qinvokable]
        fn not_today(self: Pin<&mut Sioul>, uid: &QString);

        /// « Reprendre maintenant »: a task put back for later today offered again now.
        #[qinvokable]
        fn resume_now(self: Pin<&mut Sioul>, uid: &QString);

        /// « Temps passé » after « Fait »: the minutes (0: as they are) and what was done, kept off the window's thread.
        #[qinvokable]
        fn correct_done(self: Pin<&mut Sioul>, uid: &QString, minutes: i32, did: &QString);

        /// « Après… »: a task put back until a moment chosen, JSON {after, after_start, from, title}.
        #[qinvokable]
        fn not_now_until(self: Pin<&mut Sioul>, uid: &QString, until: &QString);

        /// What is still to come today, for « Après… »: JSON [{after, after_start, from, title}].
        #[qinvokable]
        fn later_choices(self: &Sioul) -> QString;

        /// How today is: "clear", "haze", "fog".
        #[qinvokable]
        fn set_weather(self: Pin<&mut Sioul>, weather: &QString);

        /// Plan again: today's order, the one set by hand too, forgotten; a steady
        /// plan keeps it again from the plan made now (`work::plan_again`).
        #[qinvokable]
        fn plan_again(self: Pin<&mut Sioul>);

        /// A task put elsewhere in today's order, its hour never written: `to`
        /// "earlier", "later", "before <row>", "after <row>" (a task's UID, an
        /// event's file) or "at <seconds>" (`dayorder::To`); said with "Undo", or
        /// why it stays (`work::put_in_day`).
        #[qinvokable]
        fn move_in_day(self: Pin<&mut Sioul>, uid: &QString, to: &QString);

        /// Deletes a task after ten seconds to undo.
        #[qinvokable]
        fn delete_task(self: Pin<&mut Sioul>, uid: &QString);

        /// A task pinned to a time ("2026-10-06T14:30"), its time block (an
        /// event) made or moved there, as long as it is, else as the plan lays
        /// it; or left to the plan (""), its blocks to come taken away; "Undo"
        /// offered. Returns what went wrong, else "".
        #[qinvokable]
        fn set_task_at(self: Pin<&mut Sioul>, uid: &QString, at: &QString) -> QString;

        /// A task pinned to a time ("2026-10-06T14:30") for `minutes` (0: as
        /// long as its block is, else as the plan lays it): "Do at…", or a pinned step
        /// dragged in the day (docs/tasks.md, "Pinned to a time"); "Undo"
        /// offered. Returns what went wrong, else "".
        #[qinvokable]
        fn pin_task(self: Pin<&mut Sioul>, uid: &QString, at: &QString, minutes: i32) -> QString;

        /// Open tasks whose title holds `query`, `except` left out, as JSON.
        #[qinvokable]
        fn search_tasks(self: &Sioul, query: &QString, except: &QString) -> QString;


        /// Starts a focus session on a task, shown at once; returns what went wrong, else "".
        #[qinvokable]
        fn focus_start(self: Pin<&mut Sioul>, uid: &QString, minutes: i32) -> QString;

        /// Pauses the focus session, or goes on.
        #[qinvokable]
        fn focus_pause(self: Pin<&mut Sioul>);

        /// More minutes for the focus session.
        #[qinvokable]
        fn focus_extend(self: Pin<&mut Sioul>, minutes: i32);

        /// Ends the focus session, kept with where you stopped (`note`) and what was
        /// done in this round (`did`, « Ce qui a été fait »); returns what it changed.
        #[qinvokable]
        fn focus_stop(self: Pin<&mut Sioul>, done: bool, note: &QString, did: &QString) -> QString;

        /// What was done in the round just stopped on `task` (« Ce qui a été fait »), said
        /// on its card after Stop: written on its round begun at `start` (the timer's start,
        /// Unix seconds), nothing once that Stop was undone; off the window's thread.
        #[qinvokable]
        fn say_round(self: Pin<&mut Sioul>, task: &QString, start: i64, did: &QString);

        /// What was being typed for the round on `task` begun at `start` when it ended elsewhere
        /// (where you stopped, what was done): written on that round, off the window's thread.
        #[qinvokable]
        fn leave_round(self: Pin<&mut Sioul>, task: &QString, start: i64, note: &QString, did: &QString);

        /// Puts a task in the background (`uid`, "" for the task in hand),
        /// back in `minutes` or at `at` ("10:45"), else when you want, with
        /// where you stopped; returns what went wrong, else "".
        #[qinvokable]
        fn focus_background(self: Pin<&mut Sioul>, uid: &QString, minutes: i32, at: &QString, line: &QString) -> QString;

        /// Takes a task back in hand from the background; returns what went wrong, else "".
        #[qinvokable]
        fn focus_back(self: Pin<&mut Sioul>, uid: &QString) -> QString;

        /// More minutes for a task in the background before it calls you back.
        #[qinvokable]
        fn focus_more(self: Pin<&mut Sioul>, uid: &QString, minutes: i32);

        /// What to do meanwhile, as JSON: up to three tasks that fit whole in `minutes`, light for the mind.
        #[qinvokable]
        fn focus_meanwhile(self: &Sioul, minutes: i32) -> QString;

        /// Shows the notes whose names hold the words of `query`, at once
        /// (`notesview::search`): a new question, its number in the answer.
        #[qinvokable]
        fn search_notes(self: Pin<&mut Sioul>, query: &QString);

        /// « La journée »: a line written, changed, struck, taken out, made a
        /// task or an appointment, or written again today, as `order` (JSON,
        /// `daypage::Order`) says; off the window's thread, said with Undo; the
        /// page told by `answered("day-written <token>", {problem})`.
        #[qinvokable]
        fn day_write(self: Pin<&mut Sioul>, order: &QString);

        /// After a pause in typing: the notes' texts looked in for the last
        /// question, off the window's thread; the answer comes as `notes`.
        #[qinvokable]
        fn search_note_texts(self: Pin<&mut Sioul>);

        /// The outline of the text being written in the note at `path`, as
        /// JSON (`notesview::outline_json`): its headings, level, words, line.
        #[qinvokable]
        fn note_outline(self: &Sioul, path: &QString, text: &QString) -> QString;

        /// One note: text, its blocks as read (HTML), tags, checkboxes, outline, what is tied to it, as JSON.
        #[qinvokable]
        fn note(self: &Sioul, path: &QString) -> QString;

        /// The stamp of a text note's file as it is now (its "stamp" in
        /// `note`), "" for none: the page reads the note open again only when
        /// it changed (`work::note_stamp`).
        #[qinvokable]
        fn note_stamp(self: &Sioul, path: &QString) -> QString;

        /// Saves a note read as `stamp` (its "stamp" in `note`); returns JSON
        /// {problem, stamp, path, kept}: when the file changed meanwhile, this
        /// version went beside it, at `path`, and `kept` says so.
        #[qinvokable]
        fn save_note(self: Pin<&mut Sioul>, path: &QString, text: &QString, stamp: &QString) -> QString;

        /// A box of a note's checklist ticked while it is read: the item on
        /// `line` of the file, `state` "toggle", "done", "open" or
        /// "skipped", the note as read at `stamp`; returns JSON {problem,
        /// stamp}: a problem when the file changed meanwhile, nothing written
        /// (`work::tick_note`).
        #[qinvokable]
        fn tick_note(self: Pin<&mut Sioul>, path: &QString, line: i32, state: &QString, stamp: &QString) -> QString;

        /// "Put on the home screen" on a phone (`listcard::pin`): the launcher asked to place a
        /// card showing `key` ("note/<path>", "task/<uid>"); "" asks only whether it can.
        #[qinvokable]
        fn pin_list(self: &Sioul, key: &QString) -> bool;

        /// A new note in the notes folder, linking `links` (a JSON list); returns its path.
        #[qinvokable]
        fn create_note(self: Pin<&mut Sioul>, title: &QString, links: &QString) -> QString;

        /// A new note made from its card, never on the window's thread: in `folder` (a folder
        /// of the notes, "" for where new notes go), titled `title`, tied to `links` (a JSON
        /// list of addresses); answered by `note_made(token, path)`, "" when it was not made
        /// (what went wrong said in the status line). The same as `create_note` or
        /// `create_note_in` then `link_things` for each tie did on the window's thread.
        #[qinvokable]
        fn make_note(self: Pin<&mut Sioul>, token: &QString, folder: &QString, title: &QString, links: &QString);

        /// What a thing is tied to, both ways, as JSON.
        #[qinvokable]
        fn related(self: &Sioul, uri: &QString) -> QString;

        /// Ties two things, in the one that can hold the link, else locally; returns what the line says.
        #[qinvokable]
        fn link_things(self: Pin<&mut Sioul>, from: &QString, to: &QString) -> QString;

        /// The chain of ties from a thing (`chain::walk`), with the things
        /// whose "+" was pressed (`opened`, a JSON list, once per press), at a
        /// phone's bounds or a computer's: made on a worker thread, brought
        /// by `chain_ready`.
        #[qinvokable]
        fn ask_chain(self: &Sioul, uri: &QString, opened: &QString, phone: bool);

        /// Undoes a tie wherever it is written; returns what the line says.
        #[qinvokable]
        fn unlink_things(self: Pin<&mut Sioul>, from: &QString, to: &QString) -> QString;

        /// Things to tie `from` to, matching `query`, of `kind` ("" for all), as JSON.
        #[qinvokable]
        fn search_things(self: &Sioul, query: &QString, kind: &QString, from: &QString) -> QString;

        /// A new event made from its card (creation design §2): its form's fields
        /// (`edit`, as `save_event` takes them) in `calendar` ("" for the usual one), then
        /// the orders its card held before it was made (`orders`, a JSON list of the
        /// card's orders: its tasks to do before it, its category, its area…) and the
        /// ties its « Lier à… » held (`ties`, addresses), each written off the window's
        /// thread in that order; told by `event_made` with `token`.
        #[qinvokable]
        fn make_event(self: &Sioul, token: &QString, edit: &QString, calendar: &QString, orders: &QString, ties: &QString);

        /// One field of a thing changed from its side card (`things::change`): `value` as JSON,
        /// as the card sends it, `read` the field as the card read it (JSON, "null" for none, as the
        /// card sends it; "" read as none too: a list
        /// written whole is written only while its file still says it); written by the forms'
        /// thread after every order asked before it, told by `thing_written` with `token`.
        #[qinvokable]
        fn change_thing(self: &Sioul, token: &QString, kind: &QString, id: &QString, field: &QString, value: &QString, read: &QString);

        /// A number, an e-mail address or a postal address (`field`: "phones", "emails",
        /// "addresses") added to a contact's card from a message's sender, every line there
        /// kept (`things::add_line`), by the forms' thread, with its Undo; told by
        /// `thing_written` with `token`.
        #[qinvokable]
        fn add_to_contact(self: &Sioul, token: &QString, id: &QString, field: &QString, value: &QString);

        /// A new thing made from its side card (`things::make`): its fields as the card held
        /// them (`edit`, JSON), then the ties its « Lier à… » held (`ties`, addresses), one change
        /// with one Undo, by the forms' thread; told by `thing_made` with `token`.
        #[qinvokable]
        fn make_thing(self: &Sioul, token: &QString, kind: &QString, edit: &QString, ties: &QString);

        /// A thing removed from its side card (`things::remove`, Delete on its links' bar), by
        /// the forms' thread, said with « Annuler », which puts back the same thing under the
        /// same id; told by `thing_written` with `token`: {kind, id, removed, problem}.
        #[qinvokable]
        fn remove_thing(self: &Sioul, token: &QString, kind: &QString, id: &QString);

        /// One row of the supplies' inventory written (`things::change_row`): the cells changed
        /// (`fields`, JSON {field: value}) and the count typed (`count`, "" for none); `id` ""
        /// makes a supply. By the forms' thread, one change with one « Annuler »; told by
        /// `thing_written` with `token`: {kind, id, row, problem, done}.
        #[qinvokable]
        fn change_row(self: &Sioul, token: &QString, id: &QString, fields: &QString, count: &QString);

        /// A row of the inventory put back as it was (`things::take_row_back`): `done`, what the
        /// answer to its `change_row` said it did, JSON. By the forms' thread; told by
        /// `thing_written` without a token: {kind, id, row, taken, problem}.
        #[qinvokable]
        fn take_row_back(self: &Sioul, done: &QString);

        /// A new thing's line read as it is typed, for the types whose line gives fields
        /// (`things::line_read`, a movement's amount and day): {title, fields, shown}, "{}" for
        /// the others. Pure reading, no file.
        #[qinvokable]
        fn thing_line(self: &Sioul, kind: &QString, line: &QString) -> QString;

        /// The appointments whose title holds `query`, a repeating one by its times to come
        /// (`search_things`' "occurrence" rows), looked for off the window's thread and
        /// brought by `appointments_found` (a task's « Libère » field, creation design §3).
        #[qinvokable]
        fn ask_appointments(self: &Sioul, query: &QString, from: &QString);

        /// A tag's look set (`looks::set`, docs/looks.md): its type ("topic",
        /// "category", "note", "bookmark", "group", "supply", "paper", "letter"), its name (a topic's id), an icon's
        /// name or "" for none, a colour "#rrggbb" or "" for none. Returns what
        /// went wrong, else "".
        #[qinvokable]
        fn set_tag_look(self: Pin<&mut Sioul>, kind: &QString, name: &QString, icon: &QString, colour: &QString) -> QString;

        /// The bundled icons whose words begin with those typed (`looks::search_icons`),
        /// at most 120, as JSON: [{name, folder, coloured}].
        #[qinvokable]
        fn icon_search(self: &Sioul, query: &QString) -> QString;

        /// The tags of one type in use (`work::tags_in_use`, docs/looks.md), each
        /// once, as JSON: what its ⚙ gives looks to.
        #[qinvokable]
        fn tags_in_use(self: &Sioul, kind: &QString) -> QString;

        /// Every kind of thing Sioul knows and ties (`links::object_kinds`), by
        /// id, as JSON: what "Add" and "Link to…" offer on every card.
        #[qinvokable]
        fn thing_kinds(self: &Sioul) -> QString;

        /// The address of a thing known by its file or id: "mail" (a message's file), "note", "task", "event", "contact".
        #[qinvokable]
        fn uri_of(self: &Sioul, kind: &QString, id: &QString) -> QString;

        /// What a link written in `source` leads to, however it is spelled
        /// (`links::World::link_target`), as one of the Related panel's rows (JSON).
        #[qinvokable]
        fn link_target(self: &Sioul, source: &QString, href: &QString) -> QString;

        /// Whether a file, by its name, path or address, is one the desktop would start: a program, a script, an installer
        /// (on a phone, Android's installers too).
        #[qinvokable]
        fn is_program(self: &Sioul, name: &QString) -> bool;

        /// The name a file dialog's answer shows: a file's own, a phone's
        /// document's as its provider gives it (`chosen::shown_name`).
        #[qinvokable]
        fn chosen_name(self: &Sioul, url: &QString) -> QString;

        /// The window's first frame drawn: said with how long the start took, when timed (`crate::timing`).
        #[qinvokable]
        fn first_frame(self: &Sioul);

        /// A step of the start, said with how long the start took so far, when timed (`crate::timing`).
        #[qinvokable]
        fn mark(self: &Sioul, what: &QString);

        /// A view of the first page drawn ("porch", "tasks", "overlaps",
        /// "agenda"): said once from the last view kept and once fresh,
        /// with how long after the start (`perf::drawn`).
        #[qinvokable]
        fn shown(self: &Sioul, what: &QString);

        /// Whether this system keeps accounts Sioul may be shown (Android's: Murena, Google…).
        #[qinvokable]
        fn phone_accounts(self: &Sioul) -> bool;

        /// Android's own chooser of the phone's accounts; the one chosen comes back by `phone_account_chosen`
        /// (none at once on a system without one).
        #[qinvokable]
        fn choose_phone_account(self: Pin<&mut Sioul>);

        /// A budget opened: its ledger for the period around `anchor` ("2026-10-05"),
        /// its balance by `step` ("day", "week", "month", "year"), as JSON.
        #[qinvokable]
        fn budget_detail(self: &Sioul, id: &QString, anchor: &QString, step: &QString) -> QString;

        /// A folder kept here, or left on the server only (its copy here goes);
        /// returns what went wrong, else "".
        #[qinvokable]
        fn keep_folder(self: Pin<&mut Sioul>, account: &QString, folder: &QString, kept: bool) -> QString;

        /// A new folder on the server, inside the folder of server name `into`
        /// ("" for the first level); the status line says how it went.
        #[qinvokable]
        fn create_folder(self: Pin<&mut Sioul>, account: &QString, name: &QString, into: &QString);

        /// An empty folder taken off the server; the status line says how it went.
        #[qinvokable]
        fn delete_folder(self: Pin<&mut Sioul>, account: &QString, folder: &QString);

        /// A folder of an address renamed (`moving` false: `value` its new
        /// name) or moved into another (`moving` true: `value` that folder's
        /// server name, "" for the first level) on its server, its copy here
        /// and the settings naming it following; the status line says how it went.
        #[qinvokable]
        fn rename_mail_folder(self: Pin<&mut Sioul>, account: &QString, folder: &QString, value: &QString, moving: bool);

        /// A noise or a sound of nature made here ("pink", "waves"), as a file URL:
        /// minutes of it, looping, made the first time; where it cannot be made as it plays.
        #[qinvokable]
        fn noise_url(self: &Sioul, kind: &QString) -> QString;

        /// A noise or a sound of nature ("pink", "waves") played as it is made, so
        /// that it never loops, from a new seed each time, at `volume` (0 to 1), in
        /// place of the one playing (livesound.rs); false where the system's audio
        /// output cannot play it, and the window plays its file (`noise_url`).
        #[qinvokable]
        fn live_sound_start(self: &Sioul, kind: &QString, volume: f64) -> bool;

        /// The volume of the sound made as it plays, at once, 0 to 1.
        #[qinvokable]
        fn live_sound_volume(self: &Sioul, volume: f64);

        /// The sound made as it plays stopped.
        #[qinvokable]
        fn live_sound_stop(self: &Sioul);

        /// Your recordings to rest by, from the notes' `sounds` folder, as JSON.
        #[qinvokable]
        fn calm_sounds(self: &Sioul) -> QString;

        /// A task moved to another list ("account/id"), its steps with it; returns
        /// {"uid"}, {"error"}, or {"losses"} to confirm first.
        #[qinvokable]
        fn move_task(self: Pin<&mut Sioul>, uid: &QString, list: &QString, confirmed: bool) -> QString;

        /// A task tied to the appointment in `key` (an event's file), its steps
        /// and list preparing it; on a repeating event, to the time `rid`
        /// (`agenda::Turn::rid`), "" for its next; returns what went wrong, else "".
        #[qinvokable]
        fn attach_to_event(self: Pin<&mut Sioul>, uid: &QString, key: &QString, rid: &QString) -> QString;

        /// A task untied from its appointment; returns what went wrong, else "".
        #[qinvokable]
        fn detach_from_event(self: Pin<&mut Sioul>, uid: &QString) -> QString;

        /// A task made to prepare the event in `key`, paired with it, on a repeating event
        /// with the time `rid`, "" for its next: {"uid"} or {"error"}.
        #[qinvokable]
        fn steps_for_event(self: Pin<&mut Sioul>, key: &QString, rid: &QString) -> QString;

        /// What prepares the event in `key`: {task, adoptable, can}, or null.
        #[qinvokable]
        fn event_pairing(self: &Sioul, key: &QString) -> QString;

        /// A task made a step of `bigger` ("": a task of its own again):
        /// {"uid"}, {"error"}, or {"losses", "said"} to ask first (`confirmed` goes on).
        #[qinvokable]
        fn make_step_of(self: Pin<&mut Sioul>, uid: &QString, bigger: &QString, confirmed: bool) -> QString;

        /// A step said to come after its appointment, or before it (part E6), written off the
        /// window's thread: "" returned, what it refuses said on the status line.
        #[qinvokable]
        fn set_step_after(self: Pin<&mut Sioul>, uid: &QString, after: bool) -> QString;

        /// A step or a task an appointment over set aside by itself, brought back: {"uid"} or {"error"}.
        #[qinvokable]
        fn bring_back(self: Pin<&mut Sioul>, uid: &QString) -> QString;

        /// Journeys made from the event's card (journeys J2, « + » ▸ « Trajet »): JSON
        /// {side, way, start, end, both, return_start, return_end}; what went wrong, else "".
        #[qinvokable]
        fn save_journey(self: Pin<&mut Sioul>, key: &QString, journey: &QString) -> QString;

        /// The leg in `key` untied from its appointment (part E5). What went wrong, else "".
        #[qinvokable]
        fn untie_leg(self: Pin<&mut Sioul>, key: &QString) -> QString;

        /// The events the event in `key` may be made a journey of (« Trajet pour… »), as JSON [{key, title, when}].
        #[qinvokable]
        fn journey_targets(self: &Sioul, key: &QString) -> QString;

        /// The event in `key` made a journey of the event in `target` (« Trajet pour… »),
        /// on a thread of its own; said with Undo, or what went wrong on the status line.
        #[qinvokable]
        fn tie_journey(self: Pin<&mut Sioul>, key: &QString, target: &QString);

        /// A journey's way chosen on its card's pill (walk, bike, car, bus, train, other):
        /// written on a thread of its own, said with Undo, or what went wrong on the status line.
        #[qinvokable]
        fn set_journey_way(self: Pin<&mut Sioul>, key: &QString, way: &QString);

        /// Who drives a journey (« Qui conduit »): `address` "" when the person drives, else
        /// that person asked; on a thread of its own, said with Undo.
        #[qinvokable]
        fn set_journey_driver(self: Pin<&mut Sioul>, key: &QString, name: &QString, address: &QString);

        /// The person's answer to a journey asked of them (« Je m'en charge », « Pas cette fois »).
        #[qinvokable]
        fn answer_drive(self: Pin<&mut Sioul>, key: &QString, yes: bool);

        /// A step folded into its bigger task's checklist: {"uid"} (the bigger
        /// task's), {"error"}, or {"losses", "said"} to ask first.
        #[qinvokable]
        fn fold_step(self: Pin<&mut Sioul>, uid: &QString, confirmed: bool) -> QString;

        /// An item of a checklist, by its line, made a step ("step") or a task
        /// ("task"): of a task (`kind` "task", `key` its UID) or an event
        /// ("event", its file). Returns what went wrong, else "".
        #[qinvokable]
        fn convert_item(self: Pin<&mut Sioul>, kind: &QString, key: &QString, line: i32, to: &QString) -> QString;

        /// A step moved in its bigger task's sequence, before the step `before`
        /// ("": after the others); returns what went wrong, else "".
        #[qinvokable]
        fn move_step(self: Pin<&mut Sioul>, uid: &QString, before: &QString) -> QString;

        /// The address books a contact can go into, as JSON.
        #[qinvokable]
        fn address_books(self: &Sioul) -> QString;

        /// The address book a new card's form proposes, "account/id" ("" when
        /// none can be written): the one the list is filtered on, else the
        /// last one used on this device, else the first (`pim::new_contact_book`).
        #[qinvokable]
        fn new_contact_book(self: &Sioul) -> QString;

        /// Places by name for the weather; the answer comes in `places_found`.
        #[qinvokable]
        fn find_places(self: Pin<&mut Sioul>, name: &QString);

        /// The weather's place; an empty name takes the weather away.
        #[qinvokable]
        fn set_weather_place(self: Pin<&mut Sioul>, name: &QString, latitude: f64, longitude: f64);

        /// The health page: the week of the day shown, the medicines, the prescriptions, as JSON.
        #[qinvokable]
        fn health_page(self: &Sioul) -> QString;

        /// A medicine made (`id` empty) or changed (JSON); returns {"id"} or {"error"}.
        #[qinvokable]
        fn save_medicine(self: Pin<&mut Sioul>, id: &QString, edit: &QString) -> QString;

        /// A prescription made (`id` empty) or changed (JSON); returns {"id"} or {"error"}.
        #[qinvokable]
        fn save_prescription(self: Pin<&mut Sioul>, id: &QString, edit: &QString) -> QString;

        /// "Show to a doctor or pharmacist": a prescription's medicines (its
        /// id), or all those taken now (""), as JSON, read-only.
        #[qinvokable]
        fn health_for_professional(self: &Sioul, prescription: &QString) -> QString;

        /// A medicine or a prescription taken out; returns what went wrong, else "".
        #[qinvokable]
        fn remove_health(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// A dose marked taken, or not, as it happens: taken late or early, it
        /// may move the next ones (a medicine counted from its last dose). One
        /// of a day to come is refused (`health::may_answer`). Returns what
        /// went wrong, else "".
        #[qinvokable]
        fn set_dose_taken(self: Pin<&mut Sioul>, key: &QString, taken: bool) -> QString;

        /// A dose not taken, said afterwards: not asked again.
        #[qinvokable]
        fn dose_not_taken(self: Pin<&mut Sioul>, key: &QString);

        /// A dose taken late, at `time` ("09:30"); taken every few hours, the
        /// next doses come that many hours after it. Returns what went wrong, else "".
        #[qinvokable]
        fn dose_taken_at(self: Pin<&mut Sioul>, key: &QString, time: &QString) -> QString;

        /// What the late dose's question shows, as JSON.
        #[qinvokable]
        fn dose_info(self: &Sioul, key: &QString) -> QString;

        /// Answers that differ on your devices settled as you chose: taken,
        /// or not (docs/health.md, "Doses as records"). Returns what went wrong, else "".
        #[qinvokable]
        fn dose_choose(self: Pin<&mut Sioul>, key: &QString, taken: bool) -> QString;

        /// A device you say is off (`off`), or counted again: not counted for
        /// the doses until it says anything newer (docs/health.md, "Knowing").
        /// Returns what went wrong, else "".
        #[qinvokable]
        fn device_off(self: Pin<&mut Sioul>, id: &QString, off: bool) -> QString;

        /// A device silent for a week, forgotten (Settings ▸ Devices).
        #[qinvokable]
        fn device_forget(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// Settings ▸ Devices, as JSON (`share::devices`): `{ on, why, stays, rows, grid }`,
        /// a row per device, this one first (`sioul_sync::device_table::Row`),
        /// each with its five cells; `grid`, what is said around them
        /// (`sioul_sync::device_grid::Grid`: the times' names, now on this
        /// device, the areas no device is for, what is never kept back).
        #[qinvokable]
        fn devices(self: &Sioul) -> QString;

        /// What you say of a device, written into the shared settings
        /// (`share::say_of_device_said`): `field` "name" (the name you give it;
        /// "" its system's again), "area" (what it is for: work, admin,
        /// leisure joined by +; "" everything), or `at.<time>` (a cell: what
        /// comes forward on it at work, admin, leisure, meals or sleep:
        /// areas joined by +, "none" for nothing, "" as its areas say).
        /// Returns what went wrong, else "".
        #[qinvokable]
        fn device_say(self: Pin<&mut Sioul>, id: &QString, field: &QString, value: &QString) -> QString;

        /// This phone's own card in Settings ▸ Devices, as JSON (`phonecard::view`):
        /// `{ phone, allow, restricted, webview, files }`, what Android must allow,
        /// its restricted settings' card, its web view in one line and the switch
        /// for Sioul's files read over USB; `{ phone: false }` elsewhere.
        #[qinvokable]
        fn phone_card(self: Pin<&mut Sioul>) -> QString;

        /// The same, read when the window comes back: back from Sioul's page in
        /// Android, the accesses still held asked again by themselves first
        /// (`phonecard::back`); never in answer to a step of the card.
        #[qinvokable]
        fn phone_card_back(self: Pin<&mut Sioul>) -> QString;

        /// A line of what Android must allow pressed (`phonecard::ask`): "role",
        /// "contacts", "history", "notifications", "texts", "dnd", "alarms",
        /// "battery", "stars": Android's question or its page; "files-usb-on",
        /// "files-usb-off": Sioul's files read over USB allowed or not. The card again.
        #[qinvokable]
        fn phone_allow(self: Pin<&mut Sioul>, what: &QString) -> QString;

        /// A step of the restricted settings' card pressed (`access::restricted_step`):
        /// "notice", "info", "back". The card again, as `phone_card`.
        #[qinvokable]
        fn restricted_step(self: Pin<&mut Sioul>, step: &QString) -> QString;

        /// Meals, naps and the night, for the Health page, as JSON.
        #[qinvokable]
        fn needs(self: &Sioul) -> QString;

        /// Meals, naps and the night saved; returns what went wrong, else "".
        #[qinvokable]
        fn save_needs(self: Pin<&mut Sioul>, edit: &QString, shown: &QString) -> QString;

        /// A gesture of the day added, changed or taken out (`health::save_gesture`), on a
        /// thread of its own; what went wrong is said in the status line.
        #[qinvokable]
        fn save_gesture(self: Pin<&mut Sioul>, asked: &QString);

        /// A block skipped today, or not; returns what went wrong, else "".
        #[qinvokable]
        fn skip_need(self: Pin<&mut Sioul>, key: &QString, skip: bool) -> QString;

        /// Today's meals, naps and night as they are now, as JSON.
        #[qinvokable]
        fn needs_today(self: &Sioul) -> QString;

        /// The health views made again, off the window's thread (`healthView`, `missedView`, `needsView`).
        #[qinvokable]
        fn refresh_health(self: Pin<&mut Sioul>);

        /// The Health page shows the week of `day` ("2026-10-07"): made again
        /// off the window's thread, into `healthView`.
        #[qinvokable]
        fn show_health_week(self: Pin<&mut Sioul>, day: &QString);

        /// A day's meal, nap or night changed, that day only (JSON: date, key,
        /// action…; `health::change_need`); returns what went wrong, else "".
        #[qinvokable]
        fn change_need(self: Pin<&mut Sioul>, edit: &QString) -> QString;

        /// The same, by a drag on the timeline: "Undo" offered (`health::drag_need`).
        #[qinvokable]
        fn drag_need(self: Pin<&mut Sioul>, edit: &QString) -> QString;

        /// A time for you's day changed from its band's menu (JSON: key, date,
        /// action "move" with from and to, "off", "back"; `foryou::change_day`):
        /// "Undo" offered; returns what went wrong, else "".
        #[qinvokable]
        fn for_you_day(self: Pin<&mut Sioul>, edit: &QString) -> QString;

        /// What is known of how long a way takes you (JSON: pair, by; `ways::known`), for the
        /// form that says it: { own, planned }, minutes or null.
        #[qinvokable]
        fn way_known(self: &Sioul, asked: &QString) -> QString;

        /// How long a way takes you, said (JSON: pair, by, minutes; null: the rough time again;
        /// `ways::say_time`): "Undo" offered; returns what went wrong, else "".
        #[qinvokable]
        fn say_way_time(self: Pin<&mut Sioul>, asked: &QString) -> QString;

        /// A meal or a nap had already, today, before its time (JSON: date, key,
        /// from, "" for ending now): "Undo" offered (`health::had_need`).
        #[qinvokable]
        fn had_need(self: Pin<&mut Sioul>, edit: &QString) -> QString;

        /// A day's block made the usual one, every day (JSON: date, key): "Undo"
        /// offered (`health::every_day`).
        #[qinvokable]
        fn need_every_day(self: Pin<&mut Sioul>, edit: &QString) -> QString;

        /// How long a new event lasts, in minutes (Agenda ⚙; 30 unset).
        #[qinvokable]
        fn new_event_minutes(self: &Sioul) -> i32;

        /// An event's own status set ("confirmed", "tentative", "cancelled"), "Undo"
        /// offered; never a meeting with others (`pim::set_event_status`).
        #[qinvokable]
        fn set_event_status(self: Pin<&mut Sioul>, key: &QString, status: &QString) -> QString;

        /// Where a place is, with no network: its event's GEO, else the places kept (`eventplace::point`).
        #[qinvokable]
        fn event_point(self: &Sioul, geo: &QString, location: &QString) -> QString;

        /// A place asked of OpenStreetMap's geocoder once, because Map was pressed
        /// (`eventplace::locate`); `places_changed` when it answered.
        #[qinvokable]
        fn locate_place(self: Pin<&mut Sioul>, location: &QString) -> QString;

        /// Addresses suggested for `typed` (`eventplace::suggest`): `addresses_suggested`;
        /// `agenda` ("account/id"): its person's places come after yours (a child's school).
        #[qinvokable]
        fn suggest_addresses(self: Pin<&mut Sioul>, typed: &QString, agenda: &QString);

        /// A suggested address chosen: its point kept (`eventplace::keep_point`).
        #[qinvokable]
        fn keep_point(self: &Sioul, label: &QString, lat: f64, lon: f64);

        /// Whether a line said once ("map", "suggest") is to be said now: true the first time.
        #[qinvokable]
        fn first_time(self: &Sioul, which: &QString) -> bool;

        /// The service addresses are suggested from, by its name.
        #[qinvokable]
        fn address_service(self: &Sioul) -> QString;

        /// Whether addresses are suggested from the network as a place is typed.
        #[qinvokable]
        fn suggests_addresses(self: &Sioul) -> bool;

        /// The tile server, as Qt's map wants it (`https://tile.openstreetmap.org/`).
        #[qinvokable]
        fn map_tiles(self: &Sioul) -> QString;

        /// The Health page's settings (⚙): the pauses, where the errands go, the watch, as JSON.
        #[qinvokable]
        fn health_settings(self: &Sioul) -> QString;

        /// On a phone, Android's page where the alarm at waking is allowed:
        /// "exact" (Alarms & reminders), "screen" (full screen), "notifications" (`wake`).
        #[qinvokable]
        fn wake_settings(self: &Sioul, which: &QString);

        /// On a phone, "Try the alarm": rung ten seconds on, as a waking, the
        /// next waking left as it is; JSON {rings, line, fix, button} (`wake::try_now`).
        #[qinvokable]
        fn try_wake(self: &Sioul) -> QString;

        /// An overlap set aside for good; returns what went wrong, else "".
        #[qinvokable]
        fn set_overlap_aside(self: Pin<&mut Sioul>, key: &QString) -> QString;

        /// A block moved today only: `minutes` more (0: the minutes "Later" moves
        /// it by), or to start at `time` ("13:30"). Returns what went wrong, else "".
        #[qinvokable]
        fn move_need(self: Pin<&mut Sioul>, key: &QString, minutes: i32, time: &QString) -> QString;

        /// The minutes "Later" moves a block by.
        #[qinvokable]
        fn needs_later(self: &Sioul) -> i32;

        /// The Porch's doses, as JSON: {due: today's not marked yet, closed: those
        /// due while Sioul was closed}, each [{key, time, name, dose, late, doubt}].
        #[qinvokable]
        fn missed_doses(self: &Sioul) -> QString;

        /// You are at this window now: what follows you (medicines' reminders) comes here.
        #[qinvokable]
        fn touch(self: Pin<&mut Sioul>);

        /// Put away on a phone: what was marked goes out, and the other devices
        /// learn this one marks nothing until it is back (docs/health.md, "Knowing").
        #[qinvokable]
        fn going_away(self: Pin<&mut Sioul>);

        /// Back on a phone: the claims say so at once, before the next minute.
        #[qinvokable]
        fn back_here(self: Pin<&mut Sioul>);

        /// A computer's window hidden in the tray, no other window of Sioul's
        /// open, or shown again (`HIDDEN`): the Porch made once it shows.
        #[qinvokable]
        fn set_hidden(self: Pin<&mut Sioul>, hidden: bool);

        /// The pause to move, the chats' limit: "movement.minutes", "chats.enabled"…
        #[qinvokable]
        fn set_health(self: Pin<&mut Sioul>, key: &QString, value: &QString) -> QString;

        /// Minutes of focus before the pause to move; 0 when off.
        #[qinvokable]
        fn movement_minutes(self: &Sioul) -> i32;

        /// One more minute in a chat; whether chats are covered now.
        #[qinvokable]
        fn chat_minute(self: Pin<&mut Sioul>) -> bool;

        /// Whether chats are covered now.
        #[qinvokable]
        fn chats_covered(self: &Sioul) -> bool;

        /// Where a new audio memo is recorded, as a file URL; "" without a notes folder.
        #[qinvokable]
        fn memo_url(self: &Sioul) -> QString;

        /// A memo recorded: the notes are read again; returns its path in the notes.
        #[qinvokable]
        fn memo_recorded(self: Pin<&mut Sioul>, url: &QString) -> QString;

        /// A note (a picture, a PDF, a sound) moved to the vault's trash, "Undo"
        /// offered; returns what went wrong, else "".
        #[qinvokable]
        fn trash_note(self: Pin<&mut Sioul>, path: &QString) -> QString;

        /// A note renamed, what names it following; returns {"path"} or {"error"}.
        #[qinvokable]
        fn rename_note(self: Pin<&mut Sioul>, path: &QString, name: &QString) -> QString;

        /// A new note in a folder ("" for the notes' own); returns its path.
        #[qinvokable]
        fn create_note_in(self: Pin<&mut Sioul>, folder: &QString, title: &QString) -> QString;

        /// A new folder of notes in `parent`; returns what went wrong, else "".
        #[qinvokable]
        fn make_folder(self: Pin<&mut Sioul>, parent: &QString, name: &QString) -> QString;

        /// A folder renamed, its notes and their links following; returns {"path"} or {"error"}.
        #[qinvokable]
        fn rename_folder(self: Pin<&mut Sioul>, path: &QString, name: &QString) -> QString;

        /// A folder of notes deleted on a thread of its own, with what it holds
        /// (to the vault's trash, file by file), said with Undo; "" (what goes
        /// wrong is said in the status line). The window asks first what it
        /// holds (`ask("note-folder-holds")`).
        #[qinvokable]
        fn remove_folder(self: Pin<&mut Sioul>, path: &QString) -> QString;

        /// A folder of notes (`folder` true) or a note moved into another
        /// folder (`into`, "" for the first level), what names it following,
        /// on a thread of its own; said in the status line.
        #[qinvokable]
        fn move_in_notes(self: Pin<&mut Sioul>, path: &QString, into: &QString, folder: bool);

        /// A project closed, archived or opened again ("open", "waiting",
        /// "closed", "archived"), its open tasks left, marked done or taken
        /// out of it as it closes ("leave", "complete", "move"); with Undo in
        /// the status line. Returns {said} or {error}.
        #[qinvokable]
        fn set_project_state(self: Pin<&mut Sioul>, id: &QString, state: &QString, tasks: &QString) -> QString;


        /// A line of the budgets' file taken out, by its address and its row
        /// as the page showed it (JSON: day, value, label), found again by
        /// them; returns what went wrong, else "".
        #[qinvokable]
        fn remove_line(self: Pin<&mut Sioul>, uri: &QString, shown: &QString) -> QString;

        /// What the Notes page lists, "folder", "changed" or "created", and
        /// of which type, "all", "text", "sound", "pdf" or "other": kept on
        /// this device (`notesview::set_view`).
        #[qinvokable]
        fn set_notes_view(self: Pin<&mut Sioul>, show: &QString, kind: &QString);

        /// How a page was left ("sites-narrow", "notes-recent"…), kept between sessions.
        #[qinvokable]
        fn view_flag(self: &Sioul, name: &QString) -> bool;

        #[qinvokable]
        fn set_view_flag(self: Pin<&mut Sioul>, name: &QString, value: bool);

        /// A number of how a page was left on this device ("agenda-hour": the
        /// Day's and the Week's zoom, an hour's height), kept between sessions,
        /// never shared; 0 when none was kept.
        #[qinvokable]
        fn view_number(self: &Sioul, name: &QString) -> f64;

        #[qinvokable]
        fn set_view_number(self: Pin<&mut Sioul>, name: &QString, value: f64);

        /// A word of how a page was left on this device ("letters-node": the
        /// line chosen in the Letters page's folder tree, FolderTree.qml),
        /// kept between sessions, never shared; "" when none was kept.
        #[qinvokable]
        fn view_text(self: &Sioul, name: &QString) -> QString;

        /// "" forgets it.
        #[qinvokable]
        fn set_view_text(self: Pin<&mut Sioul>, name: &QString, value: &QString);

        /// What a full view's head shows on this device (`viewdisplay`,
        /// viewdisplays.rs), as JSON with every field; the view's usual state
        /// until the file is read (`reload_view_displays`).
        #[qinvokable]
        fn view_display(self: &Sioul, view: &QString) -> QString;

        /// A full view's head changed (its filters, its sort): held at once,
        /// written off the window's thread.
        #[qinvokable]
        fn set_view_display(self: Pin<&mut Sioul>, view: &QString, display: &QString);

        /// Every view's display read again, off the window's thread (an agent
        /// may have set one); `view_displays_changed` once read.
        #[qinvokable]
        fn reload_view_displays(self: Pin<&mut Sioul>);


        /// A project's billable time from one day to another, written as a
        /// spreadsheet (CSV) at a file address; returns what went wrong, else "".
        #[qinvokable]
        fn export_time_csv(self: Pin<&mut Sioul>, project: &QString, from: &QString, to: &QString, target: &QString) -> QString;

        /// Paper letters not done with, as JSON (`letters::view`).
        #[qinvokable]
        fn letters(self: &Sioul) -> QString;

        /// A paper letter's tags, as typed ("car, home"; docs/looks.md); returns what went wrong, else "".
        #[qinvokable]
        fn set_letter_tags(self: Pin<&mut Sioul>, id: &QString, tags: &QString) -> QString;

        /// A paper letter moved to a state ("received", "sent", "draft") and a folder of the person's own ("" for none): its scan moved there; returns what went wrong, else "".
        #[qinvokable]
        fn letter_move(self: Pin<&mut Sioul>, id: &QString, state: &QString, folder: &QString) -> QString;

        /// A folder of the person's own made for letters under a state's folder; returns what went wrong, else "".
        #[qinvokable]
        fn letter_new_folder(self: Pin<&mut Sioul>, state: &QString, folder: &QString) -> QString;

        /// A folder of the person's own among the letters of a state renamed
        /// or moved (`from` and `to` as `a/b`), its letters with it, on a
        /// thread of its own; said in the status line.
        #[qinvokable]
        fn letter_move_folder(self: Pin<&mut Sioul>, state: &QString, from: &QString, to: &QString);

        /// A folder of the person's own among the letters of a state taken
        /// out, its letters kept at the state's own level, on a thread of
        /// its own; said in the status line.
        #[qinvokable]
        fn letter_delete_folder(self: Pin<&mut Sioul>, state: &QString, folder: &QString);

        /// A written letter's source as the editor's form shows it (`writing::fields`): JSON.
        #[qinvokable]
        fn letter_fields(self: &Sioul, source: &QString) -> QString;

        /// The source the editor's form and body make, over the source as it was (`writing::compose`).
        #[qinvokable]
        fn letter_compose(self: &Sioul, before: &QString, form: &QString, body: &QString) -> QString;

        /// An attachment taken off the draft `id`, its copy removed (`writing::detach`): JSON.
        #[qinvokable]
        fn letter_detach(self: Pin<&mut Sioul>, id: &QString, source: &QString, file: &QString) -> QString;

        /// The attachments of the letter `from` copied beside the new draft `id` (`writing::copy_attachments`): JSON.
        #[qinvokable]
        fn letter_copy_attachments(self: Pin<&mut Sioul>, from: &QString, id: &QString, source: &QString) -> QString;

        /// A letter as the editor opens it: its source, state and PDF (`writing::open`): JSON.
        #[qinvokable]
        fn letter_open(self: &Sioul, id: &QString) -> QString;

        /// A written draft saved, its PDF beside it; a new one (`id` empty) made in `folder`; `stamp`, the source's as it was opened (`writing::save`): JSON.
        #[qinvokable]
        fn letter_save(self: Pin<&mut Sioul>, id: &QString, source: &QString, folder: &QString, stamp: &QString) -> QString;

        /// A draft's files named after its recipient (`writing::name_after`); its PDF, "" when that could not be.
        #[qinvokable]
        fn letter_name_after(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// "Mark as sent": the day, how it went, its tracking number (`writing::mark_sent`); what went wrong, else "".
        #[qinvokable]
        fn letter_mark_sent(self: Pin<&mut Sioul>, id: &QString, day: &QString, how: &QString, tracking: &QString) -> QString;

        /// "Back to draft" (`writing::back_to_draft`); what went wrong, else "".
        #[qinvokable]
        fn letter_back_to_draft(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// The cards matching a query, each with its first postal address, for a letter's recipient (`writing::recipients`): JSON.
        #[qinvokable]
        fn letter_recipients(self: &Sioul, query: &QString) -> QString;

        /// A letter format's usual greetings, closings and envelopes (`writing::usual`): JSON.
        #[qinvokable]
        fn letter_usual(self: &Sioul, format: &QString) -> QString;

        /// La Poste's page for an online registered letter (`writing::LA_POSTE_ONLINE`).
        #[qinvokable]
        fn letter_la_poste(self: &Sioul) -> QString;

        /// The folder scans of paper letters arrive in, made if missing; "" without one (`letters::folder`).
        #[qinvokable]
        fn letters_folder(self: &Sioul) -> QString;

        /// Scans chosen elsewhere (a JSON array of file addresses) linked where
        /// they are, never copied, to be read at a coming minute: JSON {said
        /// (what happened, in a sentence), add (the addresses a phone cannot
        /// link where they are, to offer as copies)} (`letters::link`).
        #[qinvokable]
        fn letters_link(self: Pin<&mut Sioul>, files: &QString) -> QString;

        /// A file a site offers, as it is offered: a folder held for it in
        /// Sioul's cache and its plain name there, the request accepted into it
        /// at once; JSON {hold, held, problem} (`downloads::hold`).
        #[qinvokable]
        fn download_hold(self: &Sioul, asked: &QString) -> QString;

        /// The card's words and places for that file, the one chosen last for
        /// the site first, as JSON; asked again as its name is changed (`downloads::offer`).
        #[qinvokable]
        fn download_offer(self: &Sioul, asked: &QString) -> QString;

        /// Bytes free on the disk of a held folder; -1 when unknown (`downloads::room`).
        #[qinvokable]
        fn download_room(self: &Sioul, hold: &QString) -> f64;

        /// Save pressed on that card: the place checked and kept for the site,
        /// the status line saying it comes; JSON {name, folder, problem} (`downloads::start`).
        #[qinvokable]
        fn download_start(self: Pin<&mut Sioul>, asked: &QString) -> QString;

        /// The file came whole and is answered: placed where you said, off the
        /// window's thread, said in the status line and by one notice
        /// (`downloads::done`); `download_filed` or `download_refused` follows.
        #[qinvokable]
        fn download_done(self: Pin<&mut Sioul>, asked: &QString);

        /// The file failed or was cut: nothing kept, said why (`downloads::failed`).
        #[qinvokable]
        fn download_failed(self: Pin<&mut Sioul>, asked: &QString);

        /// Cancel, or Sioul quitting: what came of a held file deleted (`downloads::drop_held`).
        #[qinvokable]
        fn download_drop(self: &Sioul, asked: &QString);

        /// A word of the download's card in the status line: "cancelled",
        /// "waiting", "too-many", "too-big", "refused" (`downloads::said`).
        #[qinvokable]
        fn download_said(self: Pin<&mut Sioul>, what: &QString, asked: &QString);

        /// What a download's notice opens (`sioul:download/<id>`): an address; "" unknown (`downloads::opened`).
        #[qinvokable]
        fn download_opened(self: &Sioul, address: &QString) -> QString;

        /// The money watch, as JSON (`bank::view`).
        #[qinvokable]
        fn bank(self: &Sioul) -> QString;

        /// A bank account made (`id` empty) or changed, from the dialog's JSON; returns what went wrong, if anything.
        #[qinvokable]
        fn save_bank_account(self: Pin<&mut Sioul>, id: &QString, edit: &QString) -> QString;

        #[qinvokable]
        fn remove_bank_account(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// One movement placed by hand: `budget:<id>`, "none", or "" (as the rules say):
        /// {said, ask: {payee, budget, title, way}|null} or {problem} (`payments::place`).
        #[qinvokable]
        fn place_movement(self: Pin<&mut Sioul>, account: &QString, movement: &QString, choice: &QString) -> QString;

        /// "A payment…" from a message by its file (`kind` "mail", `trust` its
        /// sender's level) or a letter by its id (`kind` "letter"): {payment,
        /// title, budgets} or {problem} (`payments::from`).
        #[qinvokable]
        fn payment_from(self: &Sioul, kind: &QString, key: &QString, trust: &QString) -> QString;

        /// Your answer, once, on whether a payee's next movements go to a budget too: what it did, in words.
        #[qinvokable]
        fn decide_payee(self: Pin<&mut Sioul>, payee: &QString, budget: &QString, way: &QString, next: bool) -> QString;

        /// A movement of the budgets page moved by its key: to `budget:<id>`,
        /// or split (`parts`: [{budget, amount}] in units, the rest in
        /// `budget:<id>`): {said, ask} or {problem} (`payments::move_movement`).
        #[qinvokable]
        fn move_movement(self: Pin<&mut Sioul>, key: &QString, choice: &QString, parts: &QString) -> QString;

        /// "Not the same payment": a source probably joined to a movement, taken apart: what went wrong, else "".
        #[qinvokable]
        fn not_same_movement(self: Pin<&mut Sioul>, key: &QString, source: &QString) -> QString;

        /// The movements that may be the same payment as this one, as JSON [{key, label, date, amount}].
        #[qinvokable]
        fn same_candidates(self: &Sioul, key: &QString) -> QString;

        /// "The same as…": two movements one payment: what went wrong, else "".
        #[qinvokable]
        fn same_movement(self: Pin<&mut Sioul>, key: &QString, other: &QString) -> QString;

        /// The Movements tab: a page of the ledger as its filters ask (JSON), as JSON (`ledger::movements`).
        #[qinvokable]
        fn movements(self: &Sioul, asked: &QString) -> QString;

        /// One movement in full, by its address, with what it allows (`ledger::movement`).
        #[qinvokable]
        fn movement_detail(self: &Sioul, address: &QString) -> QString;

        /// A movement removed by what it is made from, with Undo: {said} or {problem}.
        #[qinvokable]
        fn remove_movement(self: Pin<&mut Sioul>, address: &QString) -> QString;

        /// What you removed put back: {said} or {problem}.
        #[qinvokable]
        fn put_back_movement(self: Pin<&mut Sioul>, address: &QString) -> QString;

        /// The From mail tab: a page of money mail as its filters ask (JSON),
        /// given as `moneyMail` once read, off the window's thread.
        #[qinvokable]
        fn ask_money_mail(self: &Sioul, asked: &QString);

        /// "Not a payment" on a money mail's row (JSON {key, domain, sender, subject}), with Undo.
        #[qinvokable]
        fn not_a_payment(self: Pin<&mut Sioul>, named: &QString) -> QString;

        /// "Count it again" on a money mail's row, with Undo.
        #[qinvokable]
        fn count_again(self: Pin<&mut Sioul>, named: &QString) -> QString;

        /// The movements a money mail of that day and amount (cents, signed) may be the same payment as.
        #[qinvokable]
        fn mail_candidates(self: &Sioul, day: &QString, cents: i64) -> QString;

        /// "The same as…" from a money mail: the mail joined to that movement, with Undo.
        #[qinvokable]
        fn mail_same(self: Pin<&mut Sioul>, key: &QString, movement: &QString) -> QString;

        /// "Not the same" from a money mail's row (JSON {key, movement}), with Undo.
        #[qinvokable]
        fn mail_not_same(self: Pin<&mut Sioul>, named: &QString) -> QString;

        /// "For the declaration": a declaring budget's turnover and its register over the period holding `anchor`.
        #[qinvokable]
        fn declaration(self: &Sioul, budget: &QString, anchor: &QString) -> QString;

        /// "Save the receipts register…" into a folder you chose: {csv, pdf, html, folder} or {error}.
        #[qinvokable]
        fn save_receipts(self: &Sioul, budget: &QString, anchor: &QString, folder: &QString) -> QString;

        /// The areas ticked in the budgets' filter ("work+leisure", "" for none),
        /// kept until the hours change, a day at most (`areafilter`).
        #[qinvokable]
        fn tick_budget_areas(self: Pin<&mut Sioul>, areas: &QString);

        /// "As the hours say": your ticks in the budgets' filter forgotten.
        #[qinvokable]
        fn budget_areas_as_hours(self: Pin<&mut Sioul>);

        /// A rule for movements made (`rule` "") or changed (`rule`: the rule as
        /// shown, JSON: named by its id, or its place while it holds the same).
        #[qinvokable]
        fn save_bank_rule(self: Pin<&mut Sioul>, rule: &QString, edit: &QString) -> QString;

        #[qinvokable]
        fn remove_bank_rule(self: Pin<&mut Sioul>, rule: &QString) -> QString;

        /// A reserve made (`id` empty) or changed: its balance, its floor, its delay.
        #[qinvokable]
        fn save_reserve(self: Pin<&mut Sioul>, id: &QString, edit: &QString) -> QString;

        /// Contracts and subscriptions, as JSON (`contracts::view`).
        #[qinvokable]
        fn contracts(self: &Sioul) -> QString;

        /// A contract saved (new when `id` is empty) from the form's JSON; returns what went wrong, else "".
        #[qinvokable]
        fn save_contract(self: Pin<&mut Sioul>, id: &QString, edit: &QString) -> QString;

        /// A contract taken out; returns what went wrong, else "".
        #[qinvokable]
        fn remove_contract(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// The letter that stops a contract, drafted: {"draft"} or {"error"}.
        #[qinvokable]
        fn contract_letter(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// What a mail says of a contract (its subject, its sender), to start the form, as JSON.
        #[qinvokable]
        fn contract_from(self: &Sioul, subject: &QString, from: &QString) -> QString;

        /// The routines, as JSON: the admin window's, then yours (`work::routines`).
        #[qinvokable]
        fn routines(self: &Sioul) -> QString;


        /// Sharing with your other computers, as JSON (`share::status`); `folder` is the one being chosen, if any.
        #[qinvokable]
        fn share_status(self: &Sioul, folder: &QString) -> QString;

        /// Starts sharing through a folder, sealed with a passphrase (typed twice the first time); returns what went wrong, else "".
        #[qinvokable]
        fn start_sharing(self: Pin<&mut Sioul>, folder: &QString, passphrase: &QString, again: &QString) -> QString;

        /// Stops sharing on this computer; returns what went wrong, else "".
        #[qinvokable]
        fn stop_sharing(self: Pin<&mut Sioul>) -> QString;

        /// Exchanges with the other computers now.
        #[qinvokable]
        fn share_now(self: Pin<&mut Sioul>);

        /// Folders already shared through by your other devices (they hold a seal), as JSON: ["path", …].
        #[qinvokable]
        fn share_candidates(self: &Sioul) -> QString;

        /// Whether Sioul may read and write your files by their path (Android: "All files access").
        #[qinvokable]
        fn files_access(self: &Sioul) -> bool;

        /// Projects and budgets travel through the sharing too, or not; returns what went wrong, else "".
        #[qinvokable]
        fn set_share_projects(self: Pin<&mut Sioul>, on: bool) -> QString;

        /// The folders of the notes that never travel (a JSON list of paths from the notes folder); returns what went wrong, else "".
        #[qinvokable]
        fn set_share_never(self: Pin<&mut Sioul>, folders: &QString) -> QString;

        /// A part of what is shared ("settings", "notes"…) switched on or off on this device; returns what went wrong, else "".
        #[qinvokable]
        fn set_share_part(self: Pin<&mut Sioul>, part: &QString, on: bool) -> QString;

        /// This device's move of Sioul's lists out of the notes folder, as the
        /// window of the move asks it: the papers' and letters' folders chosen
        /// ("" for the default) and whether its part "projects" goes on. Run
        /// off the window's thread; said in the status line and in `storageMove`.
        #[qinvokable]
        fn move_lists(self: Pin<&mut Sioul>, papers: &QString, letters: &QString, carry: bool);
        /// Where a paper or a scan is now, for a `file://` link that still
        /// names its old place in the notes folder (`storage::moved_to`), as a
        /// file's address; "" for any other.
        #[qinvokable]
        fn moved_file(self: &Sioul, url: &QString) -> QString;
        /// The sentence that says a sync program is known to carry a folder
        /// chosen for papers or letters (`share::carrier_of`), or "".
        #[qinvokable]
        fn folder_carrier(self: &Sioul, folder: &QString) -> QString;
        /// The paragraph that says the trade-off of a folder of yours
        /// (notes, papers, letters) chosen inside Sioul's own folders, where
        /// it is sealed with the rest (`sealed::files::would_seal`), or "".
        #[qinvokable]
        fn folder_sealed(self: &Sioul, folder: &QString) -> QString;
        /// Settings ▸ Sealing (StorePage.qml, `storesettings::page_json`): sealed or
        /// not, what stays in clear, how it opens, the ways back, n, and the act under way.
        #[qinvokable]
        fn store_page(self: &Sioul) -> QString;
        /// A sealing begun on the page, in memory only: whether it began.
        #[qinvokable]
        fn seal_prepare(self: &Sioul) -> bool;
        /// The prepared sealing's recovery code, shown once ("" when none could be made).
        #[qinvokable]
        fn seal_code(self: &Sioul) -> QString;
        /// The person said the recovery code is kept: whether one was made.
        #[qinvokable]
        fn seal_confirm_code(self: &Sioul) -> bool;
        /// The prepared sealing's passphrase ("" for none): "" or why not.
        #[qinvokable]
        fn seal_passphrase(self: &Sioul, passphrase: &QString, sharing: bool) -> QString;
        /// "Seal now": refused until the code is said kept; else begun on a thread.
        #[qinvokable]
        fn seal_now(self: &Sioul) -> bool;
        /// The prepared sealing let go: nothing was written.
        #[qinvokable]
        fn seal_drop(self: &Sioul);
        /// A phone whose store's key is gone: what is sealed set aside, Sioul started again in clear.
        #[qinvokable]
        fn start_again_here(self: &Sioul) -> bool;
        /// A phone whose store did not open: a way back typed (`way` "code" or "passphrase") opens
        /// it again, what it said on the page: whether it began.
        #[qinvokable]
        fn open_again_here(self: &Sioul, way: &QString, typed: &QString) -> bool;
        /// Back in clear, begun on a thread of its own: whether it began.
        #[qinvokable]
        fn unseal_store_here(self: &Sioul) -> bool;
        /// "Stop for now" on a sealing under way: it stops between two turns of its move (phonestore.rs).
        #[qinvokable]
        fn seal_stop(self: &Sioul);
        /// A sealing stopped for now, gone on with where it stopped: whether it began.
        #[qinvokable]
        fn seal_go_on(self: &Sioul) -> bool;
        /// The passphrase way changed or added, the current one (or, "", the keyring's answer)
        /// first: begun on a thread, what it said on the page.
        #[qinvokable]
        fn change_store_passphrase(self: &Sioul, current: &QString, passphrase: &QString, sharing: bool) -> bool;
        /// A way back taken out (a security key by its serial), the proof first; the last one only
        /// with `accept_loss`: begun on a thread, what it said on the page.
        #[qinvokable]
        fn remove_store_way(self: &Sioul, kind: &QString, card: &QString, current: &QString, accept_loss: bool) -> bool;
        /// A new recovery code, shown once and kept nowhere yet: the one before still opens.
        #[qinvokable]
        fn new_recovery_code(self: &Sioul) -> QString;
        /// The new recovery code said kept: kept in place of the one before, which stops.
        #[qinvokable]
        fn keep_new_recovery_code(self: &Sioul) -> bool;
        /// The new recovery code let go, unkept: the one before still opens.
        #[qinvokable]
        fn drop_new_recovery_code(self: &Sioul);
        /// The security keys known here kept as ways back: what was done, on the page.
        #[qinvokable]
        fn add_card_ways(self: &Sioul);
        /// Whether `typed` is group `group` (from 0) of the recovery code shown (`storekey::code_group_is`).
        /// The code is written where a dialog chose by the act "store-code-save" (`act_off`).
        #[qinvokable]
        fn code_group_is(self: &Sioul, code: &QString, group: i32, typed: &QString) -> bool;

        /// A recovery code put on a phone's clipboard, marked sensitive (Secrets.java): false
        /// elsewhere, where the window copies it itself.
        #[qinvokable]
        #[cxx_name = "copySecret"]
        fn copy_secret(self: &Sioul, text: &QString) -> bool;

        /// A recovery code shows (or no longer): a phone's window kept from captures meanwhile
        /// (Secrets.java). Nothing elsewhere.
        #[qinvokable]
        #[cxx_name = "secretShown"]
        fn secret_shown(self: &Sioul, on: bool);
        /// A copy in clear into the folder `url` chose (clients' files with `clients`): begun on a thread.
        #[qinvokable]
        fn export_store_copy(self: &Sioul, url: &QString, clients: bool) -> bool;
        /// The check (`repair`: mended too): begun on a thread, its summary on the page.
        #[qinvokable]
        fn check_store(self: &Sioul, repair: bool) -> bool;
        /// What another program opens for a file (a URL or a path): itself, or,
        /// sealed (a paper, a letter, a note's file placed inside Sioul's
        /// folders), a copy in clear in Sioul's cache.
        #[qinvokable]
        fn openable_url(self: &Sioul, target: &QString) -> QString;
        /// n, the earlier versions of each file kept, for every process (`Store::set_versions`).
        #[qinvokable]
        fn set_versions_kept(self: &Sioul, n: i32);
        /// Sioul's old files out of this device's notes folder, on your press
        /// in Settings ▸ Sharing once every device moved (`storage::take_out`).
        /// Off the window's thread; said in the status line and in `storageMove`.
        #[qinvokable]
        fn take_out_old_files(self: Pin<&mut Sioul>);

        /// On a phone: whether a sync app carries the notes folder, as you
        /// say (Sioul cannot read its settings there). Returns what went wrong, else "".
        #[qinvokable]
        fn set_notes_carried(self: Pin<&mut Sioul>, carried: bool) -> QString;

        /// The versions kept here before other devices' changes whose file's
        /// name holds `filter`, listed off the window's thread: `share_listed`
        /// brings them, as JSON [{"part", "name", "more", "files": [{"file", "shown", "count", "versions": [{"stamp", "when", "size"}]}]}].
        #[qinvokable]
        fn share_history(self: Pin<&mut Sioul>, filter: &QString);

        /// What putting a version back would change, in a sentence, said before it is done.
        #[qinvokable]
        fn share_put_back_preview(self: &Sioul, part: &QString, file: &QString, stamp: &QString) -> QString;

        /// A file put back as it was (`stamp`), the one there now kept too, then
        /// sent, off the window's thread: `share_put_back_done` says how it went.
        #[qinvokable]
        fn share_put_back(self: Pin<&mut Sioul>, part: &QString, file: &QString, stamp: &QString);

        /// The files gone at once from a folder of notes or papers ("files/notes/")
        /// taken out everywhere, as you said; returns what went wrong, else "".
        #[qinvokable]
        fn share_confirm_gone(self: Pin<&mut Sioul>, store: &QString) -> QString;

        /// The health file's medicines held as gone ("data/health.toml")
        /// taken out, here and everywhere, as you said; returns what went
        /// wrong, else "".
        #[qinvokable]
        fn share_take_out_medicines(self: Pin<&mut Sioul>, file: &QString) -> QString;

        /// The notes and papers gone many at once here and held until they
        /// leave by themselves, as the last exchange left them, in words, as
        /// JSON (`share::withheld`): for the Porch to say once.
        #[qinvokable]
        fn share_withheld(self: &Sioul) -> QString;

        /// "Put them back": the notes or papers held after going many at
        /// once from a folder of the records ("files/notes/") written back
        /// where they were, off the window's thread (thousands take half a
        /// minute), then an exchange: `share_withheld_back` says how it went.
        #[qinvokable]
        fn share_put_back_withheld(self: Pin<&mut Sioul>, store: &QString);

        /// « Take them from your other devices »: the days' file that does not
        /// read here set aside and written again from every device's records
        /// (`share::set_aside_days`), off the window's thread, then an exchange:
        /// `share_days_taken_back` says how it went.
        #[qinvokable]
        fn share_set_aside_days(self: Pin<&mut Sioul>);

        /// "Take them out now": the notes or papers held after going many at
        /// once from a folder of the records taken out everywhere, those
        /// alone, then an exchange; returns what went wrong, else "".
        #[qinvokable]
        fn share_take_out_withheld(self: Pin<&mut Sioul>, store: &QString) -> QString;

        /// One of Settings ▸ Sharing's acts that waits for the exchange running, made off the
        /// window's thread, one after the other (`share_act`; I/O audit #10): `act` "never"
        /// {folders}, "stop", "part" {part, on}, "carried" {carried}, "gone" {store},
        /// "medicines" {file}, "withheld-out" {store}, "device-files" {id}. Answered by
        /// `share_acted(token, problem)`, "" when it went through.
        #[qinvokable]
        fn share_act(self: Pin<&mut Sioul>, token: &QString, act: &QString, json: &QString);

        /// The answer of the sharing act `token` heard by a host on screen that says it right
        /// under the control that asked (the Porch's withheld card): the status line says
        /// nothing of it (R97-13, review 100 R100-1). Called while `share_acted` is being
        /// heard, never after.
        #[qinvokable]
        fn share_heard(self: &Sioul, token: &QString);

        /// What "Remove its files" would take out for another device, and
        /// what stays, in words, as JSON (`share::device_files`): `{ text, live }`.
        #[qinvokable]
        fn device_files(self: &Sioul, id: &QString) -> QString;

        /// "Remove its files" (Settings ▸ Your folder and sharing): the
        /// device forgotten first while it counts, then everything it wrote
        /// in the folder taken out (`share::remove_device_files`), then an
        /// exchange; returns what went wrong, else "".
        #[qinvokable]
        fn device_remove_files(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// What switching Notes or Papers on would send, counted off the
        /// window's thread: `share_estimated` brings it.
        #[qinvokable]
        fn share_estimate(self: Pin<&mut Sioul>, part: &QString);

        /// Sioul's own spam filter as the mail settings show it (`spam::status`), as JSON.
        #[qinvokable]
        fn spam_status(self: &Sioul) -> QString;

        /// "Train now", on any device: the corpus brought up to date, then a
        /// training, off the window's thread; `spam_changed` says how it goes.
        /// `named`: the addresses its sentence named (a JSON list,
        /// `train_named`), kept as your consent for a Microsoft address
        /// among them (`sioul_learn::consent`). Returns why it did not start, else "".
        #[qinvokable]
        fn spam_train(self: Pin<&mut Sioul>, named: &QString) -> QString;

        /// The training running stops at its next step.
        #[qinvokable]
        fn spam_stop(self: Pin<&mut Sioul>);

        /// The Porch's word on this device's training (`spam::card`): the
        /// first one learning, then how long it took, or the guard that
        /// stopped one too long; {text, guarded} as JSON, "" for none.
        #[qinvokable]
        fn spam_card(self: &Sioul) -> QString;

        /// That card put away; with `again` ("Try again"), the guard's mark
        /// gone first. Returns what went wrong, else "".
        #[qinvokable]
        fn spam_card_away(self: Pin<&mut Sioul>, again: bool) -> QString;

        /// Mail's topics and their senders' rules (`topics::view`), as JSON.
        #[qinvokable]
        fn topics(self: &Sioul) -> QString;

        /// Gives messages (a JSON list of keys; a mailbox row's keys as a list
        /// within it, one message) the topic `topic`, or none (""), with Undo.
        #[qinvokable]
        fn tag_messages(self: Pin<&mut Sioul>, keys: &QString, topic: &QString);

        /// "+ Topic": a topic named `name` made, and the messages of `keys`
        /// given it, in one act with Undo. Returns what went wrong, else "".
        #[qinvokable]
        fn new_topic(self: Pin<&mut Sioul>, keys: &QString, name: &QString) -> QString;

        /// `Always <topic> for this sender` (`rule` "always"), "Never" ("never"),
        /// or the rule taken off ("off"), for the sender of the message `key`; with Undo.
        #[qinvokable]
        fn sender_topic(self: Pin<&mut Sioul>, key: &QString, topic: &QString, rule: &QString);

        /// A sender's rule taken off from the settings' page, by its address; with Undo.
        #[qinvokable]
        fn forget_sender_topic(self: Pin<&mut Sioul>, address: &QString, topic: &QString);

        /// A topic renamed; returns what went wrong, else "".
        #[qinvokable]
        fn rename_topic(self: Pin<&mut Sioul>, topic: &QString, name: &QString) -> QString;

        /// A topic removed, with Undo.
        #[qinvokable]
        fn remove_topic(self: Pin<&mut Sioul>, topic: &QString);

        /// Looks for the groups Sioul noticed, off the window's thread; `topicGroups` follows.
        #[qinvokable]
        fn find_topic_groups(self: Pin<&mut Sioul>);

        /// "Name it": the group at `index` of `topicGroups` made a topic named
        /// `name`, its messages given it, with Undo. Returns what went wrong, else "".
        #[qinvokable]
        fn name_topic_group(self: Pin<&mut Sioul>, index: i32, name: &QString) -> QString;

        /// "Always a topic…": the sender at `index` of `topicGroups`' senders
        /// given `Always <topic>` for the topic named `name` (made when none
        /// has that name), with Undo. Returns what went wrong, else "".
        #[qinvokable]
        fn name_topic_sender(self: Pin<&mut Sioul>, index: i32, name: &QString) -> QString;

        /// The topic presets not started yet, for "Add a topic" (JSON [{id, name}]).
        #[qinvokable]
        fn topic_presets(self: &Sioul) -> QString;

        /// A topic preset started as a topic of yours, with Undo. Returns what went wrong, else "".
        #[qinvokable]
        fn start_topic_preset(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// Day one's card for the Porch ("Sioul sorted your mail into…"), "" for none.
        #[qinvokable]
        fn topics_card(self: &Sioul) -> QString;

        /// The Porch's line where Sioul's own GitHub connector was on: GitHub now comes as an extension; "" for none.
        #[qinvokable]
        fn github_invite(self: &Sioul) -> QString;

        /// The mail filters as Mail ▸ ⚙ shows them (`filters::view`): each
        /// filter in words, the addresses, their folders, the editor's words, as JSON.
        #[qinvokable]
        fn mail_filters(self: &Sioul) -> QString;

        /// The list of mail filters written, in its order (JSON, as
        /// `mail_filters` gives them), from the list the editor showed
        /// (`shown`): its change set over the filters as they are now. Returns
        /// what went wrong, else "".
        #[qinvokable]
        fn set_mail_filters(self: Pin<&mut Sioul>, filters: &QString, shown: &QString) -> QString;

        /// One filter being edited, in words: {said, problem, only}, as JSON.
        #[qinvokable]
        fn mail_filter_said(self: &Sioul, filter: &QString) -> QString;

        /// "Try it": what one filter being edited takes in the inboxes now,
        /// counted off the window's thread; `mail_filters_found` brings it.
        #[qinvokable]
        fn mail_filter_try(self: Pin<&mut Sioul>, filter: &QString);

        /// What every filter would do in the inboxes now, read mail included,
        /// found off the window's thread; `mail_filters_found` brings it.
        #[qinvokable]
        fn mail_filters_preview(self: Pin<&mut Sioul>);

        /// What the preview said, done after ten seconds to undo; returns why not, else "".
        #[qinvokable]
        fn mail_filters_run(self: Pin<&mut Sioul>) -> QString;

        /// The lists of the mail you called spam, looked for off the window's
        /// thread; `leave_spam_found` brings them.
        #[qinvokable]
        fn leave_spam_look(self: Pin<&mut Sioul>);

        /// "Leave these lists": the lists named (JSON, their keys) left after
        /// ten seconds to undo, those that still meet the rule then.
        #[qinvokable]
        fn leave_spam_run(self: Pin<&mut Sioul>, keys: &QString);

        /// A new mail filter from a search's conditions ({conditions, match},
        /// MailSearch.qml's "Make it a filter…"), last in the list and opened
        /// in the editor the next time Mail ▸ ⚙ shows it; returns what went wrong, else "".
        #[qinvokable]
        fn new_mail_filter(self: Pin<&mut Sioul>, given: &QString) -> QString;
        /// "Make it a filter…" once mail's filters are rules: a new rule's
        /// draft from the search (JSON {rule, note}); "" before the fold.
        #[qinvokable]
        fn rule_from_search(self: &Sioul, given: &QString) -> QString;

        /// What a rule can be made of: the core's declarations, in your words (JSON).
        #[qinvokable]
        fn rules_catalogue(self: &Sioul) -> QString;

        /// What a rule's values choose among, by the value's kind (JSON).
        #[qinvokable]
        fn rules_choices(self: &Sioul) -> QString;

        /// A rule being edited (JSON) in words: {sentence, problem}.
        #[qinvokable]
        fn rule_sentence(self: &Sioul, rule: &QString) -> QString;

        /// What a rule (JSON) would have done in the last 30 days, found off
        /// the window's thread; `rules_previewed` brings it.
        #[qinvokable]
        fn rule_preview(self: Pin<&mut Sioul>, rule: &QString);

        /// Take MCP rule-preview requests and show their full reports only in the Rules page.
        #[qinvokable]
        fn take_private_rule_previews(self: Pin<&mut Sioul>);

        /// A rule (JSON) saved; `also`: for the last 30 days too, once each.
        /// Returns {id, error} as JSON.
        #[qinvokable]
        fn save_rule(self: Pin<&mut Sioul>, rule: &QString, also: bool) -> QString;

        /// A rule turned on or off, said in the status line; written off the
        /// window's thread, in the order pressed.
        #[qinvokable]
        fn set_rule_on(self: Pin<&mut Sioul>, id: &QString, on: bool);

        /// A rule removed, with Undo in the status line.
        #[qinvokable]
        fn remove_rule(self: Pin<&mut Sioul>, id: &QString);

        /// Several rules removed at once (a JSON list of ids), one Undo for all.
        #[qinvokable]
        fn remove_rules(self: Pin<&mut Sioul>, ids: &QString);

        /// Several rules copied at once (a JSON list of ids), the copies off, one Undo for all.
        #[qinvokable]
        fn duplicate_rules(self: Pin<&mut Sioul>, ids: &QString);

        /// Several rows turned on or off at once: your rules and the presets the engine runs
        /// (two JSON lists of ids), said once, one Undo for all.
        #[qinvokable]
        fn set_rules_on(self: Pin<&mut Sioul>, rules: &QString, presets: &QString, on: bool);

        /// What converting the older settings into rules would do: {becomes, stays}, each [{kind, sentence, why}] (JSON).
        #[qinvokable]
        fn rules_migrate_plan(self: &Sioul) -> QString;

        /// A project's mail card over its rules (JSON: {blocks: [{id, on, lists, sentence,
        /// rule, route}], others: [{id, on, sentence}], routes, readOnly}).
        #[qinvokable]
        fn project_mail(self: &Sioul, project: &QString) -> QString;

        /// A block of a project's mail card written (its lists, JSON by field), or a new one
        /// made (`id` empty), with Undo in the status line; {id, error} as JSON.
        #[qinvokable]
        fn set_project_mail(self: Pin<&mut Sioul>, project: &QString, id: &QString, lists: &QString) -> QString;

        /// A budget's mail card over its rules (JSON, as `project_mail`'s; its budget's
        /// mail rules not folded yet among `others`, read-only).
        #[qinvokable]
        fn budget_mail(self: &Sioul, budget: &QString) -> QString;

        /// A block of a budget's mail card written (its lists, JSON by field), or a new one
        /// made (`id` empty), its way set when `way` is given ("debit" money out, "credit"
        /// money in, "" as it is), with Undo in the status line; {id, error} as JSON.
        #[qinvokable]
        fn set_budget_mail(self: Pin<&mut Sioul>, budget: &QString, id: &QString, lists: &QString, way: &QString) -> QString;

        /// A budget's mail rules kept in the budgets' file by your choice (the fold's Undo)
        /// made rules again, said with Undo: at once when every device runs phase 10,
        /// else once they do. "" when done, else what went wrong.
        #[qinvokable]
        fn fold_budget_mail(self: Pin<&mut Sioul>, budget: &QString) -> QString;

        /// The older settings converted into rules, as one act, said with Undo.
        #[qinvokable]
        fn rules_migrate(self: Pin<&mut Sioul>);

        /// One act of a rule (JSON, as the table's view gave it) undone.
        #[qinvokable]
        fn undo_rule_act(self: Pin<&mut Sioul>, act: &QString);

        /// "Not for this one": the rule leaves that object alone from now on.
        #[qinvokable]
        fn rule_not_for_this_one(self: Pin<&mut Sioul>, rule: &QString, object: &QString);

        /// A rule drafted from a message (its file): JSON, or {error}.
        #[qinvokable]
        fn rule_from_message(self: &Sioul, key: &QString) -> QString;

        /// A rule drafted from a preset (its id): JSON, or {error}.
        #[qinvokable]
        fn rule_from_preset(self: &Sioul, id: &QString) -> QString;

        /// A preset the engine runs turned on or off (its row in Settings ▸
        /// Rules, its one place), said in the status line; written off the
        /// window's thread, in the order pressed.
        #[qinvokable]
        fn set_preset_on(self: Pin<&mut Sioul>, id: &QString, on: bool);

        /// One of a preset's choices ticked or not ("missed-call-task": the
        /// ways of the calls it answers), said in the status line.
        #[qinvokable]
        fn set_preset_choice(self: Pin<&mut Sioul>, id: &QString, choice: &QString, on: bool);

        /// A call's card (calls.rs, `card`): who, when, how long, which way,
        /// answered or not, on which phone, and its ties; JSON, {gone} once
        /// its phone no longer keeps it.
        #[qinvokable]
        fn call_card(self: &Sioul, address: &QString) -> QString;

        /// A text's card (texts.rs, `card`; docs/texts.md, "A text is an
        /// object"): whom it is with, their number, when it was written and
        /// when it arrived, on which phone, its words and its media said;
        /// JSON, {gone} once this device no longer shows it.
        #[qinvokable]
        fn text_card(self: &Sioul, address: &QString) -> QString;

        /// What texts are tied to (a JSON list of their addresses), for the
        /// Texts page's thread: JSON {address: [{uri, kind, title, detail,
        /// how}]}, the texts tied to nothing left out.
        #[qinvokable]
        fn text_ties(self: &Sioul, addresses: &QString) -> QString;

        /// What "Add a rule…" offers to start from, found off the window's
        /// thread; `rules_starts_found` brings {messages, presets} as JSON.
        #[qinvokable]
        fn rules_starts_ask(self: Pin<&mut Sioul>);

        /// Whether a rule can start from this message (its file): never from
        /// mail the Porch holds. Asked as a message's menu opens.
        #[qinvokable]
        fn rule_offered(self: &Sioul, key: &QString) -> bool;

        /// Whether a project names who helps with it (`handover::known`): a message's menu offers
        /// « Forward to who helps me » then. Read from memory alone.
        #[qinvokable]
        fn helper_known(self: &Sioul) -> bool;

        /// A general model of task (JSON: {id, name, prefix, list, business_days,
        /// estimate, supplies}; no id for a new one) kept with the rules, set over
        /// the stored model (`wiring::save_model`), by the settings' writer, never
        /// on the window's thread; `rule_model_saved` answers with the window's token.
        #[qinvokable]
        fn save_rule_model(self: Pin<&mut Sioul>, token: &QString, model: &QString);

        /// The other devices' files fetched from the server too, or not, on
        /// this device (docs/database.md); returns what went wrong, else "".
        #[qinvokable]
        fn set_share_backup(self: Pin<&mut Sioul>, on: bool) -> QString;

        /// This device's own files sent to that server too, beside the sync
        /// app, or not, on this device (docs/database.md, "Sent to the server
        /// too"); returns what went wrong, else "".
        #[qinvokable]
        fn set_share_send(self: Pin<&mut Sioul>, on: bool) -> QString;

        /// "Send everything again": this device's files sent to the server
        /// again, whatever was sent before, then the others' fetched; off the
        /// window's thread, said in the panel's status (docs/database.md).
        #[qinvokable]
        fn share_send_again(self: Pin<&mut Sioul>);

        /// The sharing folder's place on the server, given by hand
        /// ("Documents/Sioul", or its address; "" to look for it by itself),
        /// looked at off the window's thread; returns what went wrong, else "".
        #[qinvokable]
        fn share_backup_place(self: Pin<&mut Sioul>, place: &QString) -> QString;

        /// Starts sharing through a folder of an account's files that Sioul
        /// keeps in step itself, no sync app (`account`: its id; `place`:
        /// "Documents/Sioul"), joined or made there, off the window's thread:
        /// `share_started` says how it went.
        #[qinvokable]
        fn start_sharing_on_server(self: Pin<&mut Sioul>, account: &QString, place: &QString, passphrase: &QString, again: &QString);

        /// Signs in to a Nextcloud through its own page, in the browser
        /// ("murena", or another's address), to join your other devices
        /// (`join::sign_in`), off the window's thread: `join_changed` says
        /// each step, `join_status` where it stands.
        #[qinvokable]
        fn join_sign_in(self: Pin<&mut Sioul>, server: &QString);

        /// The sign-in's page opened again in the browser.
        #[qinvokable]
        fn join_open_again(self: Pin<&mut Sioul>);

        /// "Look again": the server looked through again for the sharing
        /// folder, with the sign-in held, off the window's thread (`join::look_again`).
        #[qinvokable]
        fn join_look_again(self: Pin<&mut Sioul>);

        /// Cancel: the sign-in stops where it is; an app password given
        /// already is given back to its server and forgotten here.
        #[qinvokable]
        fn join_cancel(self: Pin<&mut Sioul>);

        /// Where a sign-in and its joining stand, as JSON (`join::status`):
        /// {step, host, signed, places, problem, lines, needs}.
        #[qinvokable]
        fn join_status(self: &Sioul) -> QString;

        /// Joins the sharing through `place` on the server signed in to, with
        /// the passphrase (typed once, checked against the seal; `again` for
        /// a new sharing there), off the window's thread (`join::join`).
        #[qinvokable]
        fn join_folder(self: Pin<&mut Sioul>, place: &QString, passphrase: &QString, again: &QString);

        /// The join's result read, or a failed sign-in left: nothing said any more.
        #[qinvokable]
        fn join_done(self: Pin<&mut Sioul>);

        /// "Does this phone replace …?" answered, once (`join::replace`):
        /// `yes`, this phone's entry says it replaces `device`. Returns what
        /// went wrong, else "".
        #[qinvokable]
        fn join_replace(self: Pin<&mut Sioul>, device: &QString, yes: bool) -> QString;

        /// A folder's own folders, for Sioul's folder browser, as JSON: {"path", "parent", "folders", "readable"}.
        #[qinvokable]
        fn folders_in(self: &Sioul, path: &QString) -> QString;

        /// Android: its own switch for "All files access" (or the older question before Android 11).
        #[qinvokable]
        fn ask_files_access(self: Pin<&mut Sioul>);

        /// A phone's notes in Documents, for the Notes page: JSON {offer, limited}
        /// (`storage::notes_documents`); on a computer, both false.
        #[qinvokable]
        fn notes_documents(self: &Sioul) -> QString;

        /// A line of the budgets' file changed: label, amount, date; found again
        /// by its address and its row as the page showed it (JSON: day, value,
        /// label). Returns what went wrong, else "".
        #[qinvokable]
        fn change_line(self: Pin<&mut Sioul>, uri: &QString, shown: &QString, label: &QString, amount: f64, date: &QString) -> QString;

        /// The sites kept in Sioul, as JSON.
        #[qinvokable]
        fn site_list(self: &Sioul) -> QString;

        /// A site's notification: kept for the Porch, and told at once in
        /// real time or for a call; `key`, the web notice's own (its tag, ""
        /// without one). Whether a desktop notice was posted or waits: the
        /// Sites page then keeps the web notice, to click it later.
        #[qinvokable]
        fn site_notified(self: Pin<&mut Sioul>, id: &QString, key: &QString, title: &QString, text: &QString) -> bool;

        /// A site withdrew a notification: Sioul's notice of a call goes too
        /// (answered, or over); a message's stays its minutes.
        #[qinvokable]
        fn site_notice_closed(self: &Sioul, id: &QString, key: &QString);

        /// A site opened: what it notified is seen.
        #[qinvokable]
        fn site_seen(self: Pin<&mut Sioul>, id: &QString);

        /// What the sites notified, for the Porch, as JSON.
        #[qinvokable]
        fn site_notices(self: &Sioul) -> QString;

        /// The site a sender's mail announces: {"id", "name"}, else "".
        #[qinvokable]
        fn site_for_sender(self: &Sioul, sender: &QString) -> QString;

        /// A site's setting: "realtime", "muted", "background" (true or false), or "site" (its kind).
        #[qinvokable]
        fn set_site(self: Pin<&mut Sioul>, id: &QString, field: &QString, value: &QString) -> QString;

        /// The sites offered when adding one, for a country and a region ("" for yours): JSON.
        #[qinvokable]
        fn site_presets(self: &Sioul, country: &QString, region: &QString) -> QString;

        /// A site added: {"name", "url", "category", "area", "announced_by"}; returns {"id"} or {"error"}.
        #[qinvokable]
        fn add_site(self: Pin<&mut Sioul>, edit: &QString) -> QString;

        /// The usual sites as a menu: countries, their groups, the sites (JSON).
        #[qinvokable]
        fn site_presets_tree(self: &Sioul) -> QString;

        /// Several usual sites pinned at once (a JSON list); returns {"added", "error"}.
        #[qinvokable]
        fn add_sites(self: Pin<&mut Sioul>, rows: &QString) -> QString;

        /// A site moved one place up (-1) or down (1); returns what went wrong, else "".
        #[qinvokable]
        fn move_site(self: Pin<&mut Sioul>, id: &QString, delta: i32) -> QString;

        /// A site taken out of Sioul (⋮ ▸ Remove), by the forms' thread; its sign-ins stay in
        /// its profile until cleared. The page told by `thing_written` with `token`:
        /// {kind "site", id, removed, problem} (`sites::remove_off`).
        #[qinvokable]
        fn remove_site(self: &Sioul, token: &QString, id: &QString);

        /// Android: a site opened in Sioul's own screen around the system's
        /// web view, or its address for the browser where this device's web
        /// view cannot carry it (siteview.rs); `look`, Sioul's colours for the
        /// screen's bar (JSON). {"here": true}, {"browser": address,
        /// "problem"}, or {"problem"} for a site gone.
        #[qinvokable]
        fn site_open(self: &Sioul, id: &QString, look: &QString) -> QString;

        /// A site whose view is refused, asked once from Sioul's own network
        /// door, on a thread of its own (`sites::check_off`); the answer comes
        /// in `site_checked`.
        #[qinvokable]
        fn site_check(self: &Sioul, id: &QString);

        /// The sites kept in the browser on this device, read on a thread of
        /// its own; `engine`, the sites' web engine, those kept with another
        /// dropped ("" while it is not known: `sites::outside_off`). The
        /// answer comes in `sites_outside_said`.
        #[qinvokable]
        fn sites_outside(self: &Sioul, engine: &QString);

        /// A site kept in the browser on this device with `engine`, or taken
        /// back into Sioul ("" for `engine`), written on a thread of its own
        /// (`sites::set_outside_off`); the answer comes in `sites_outside_said`.
        #[qinvokable]
        fn set_site_outside(self: &Sioul, id: &QString, engine: &QString);

        /// Whether this build carries Sioul's own Google key: then no key of your own is needed.
        #[qinvokable]
        fn google_built_in(self: &Sioul) -> bool;

        /// What the dialog that asks an account's password again shows for
        /// its server `host`, as JSON: `guide` and `field` in your language,
        /// `url` where its app password is made; `{}` when the server takes
        /// the account's own password (`sioul_sync::AppPasswords::words`).
        #[qinvokable]
        fn app_password_for(self: &Sioul, host: &QString) -> QString;

        /// The camera, microphone and speaker of calls in sites, by their names: {"camera", "microphone", "speaker"}.
        #[qinvokable]
        fn call_devices(self: &Sioul) -> QString;

        /// One of them chosen ("camera", "microphone", "speaker"); "" for the system's own.
        #[qinvokable]
        fn set_call_device(self: Pin<&mut Sioul>, which: &QString, name: &QString) -> QString;

        /// The script every site's page runs for its calls (src/calls.js): the
        /// devices chosen, changed during a call; called with the names and a token.
        #[qinvokable]
        fn calls_script(self: &Sioul) -> QString;

        /// "missing", "unauthenticated", "locked" or "unlocked".
        #[qinvokable]
        fn bitwarden_state(self: &Sioul) -> QString;

        /// Unlocks Bitwarden, off the window's thread: a ticket at once, the
        /// answer ({"ok"}, {"factor", "key"}, {"new_device"} or {"error"}) with
        /// `bitwarden_answered` (sites.rs).
        #[qinvokable]
        fn bitwarden_unlock(self: Pin<&mut Sioul>, password: &QString, provider: i32, code: &QString) -> i32;

        /// Locks Bitwarden again: its logins leave memory.
        #[qinvokable]
        fn bitwarden_lock(self: Pin<&mut Sioul>);

        /// Sends the e-mail second step's code, off the window's thread: a
        /// ticket, then what went wrong, else "", with `bitwarden_answered`.
        #[qinvokable]
        fn bitwarden_send_code(self: Pin<&mut Sioul>, password: &QString) -> i32;

        /// Begins a passkey login, off the window's thread: a ticket, then
        /// {"page", "script"} for the key's window, or {"error"}, with `bitwarden_answered`.
        #[qinvokable]
        fn bitwarden_passkey_begin(self: Pin<&mut Sioul>) -> i32;

        /// The key's answer from that window: the vault opened with it, off the
        /// window's thread: a ticket, then {"ok"} or {"error"}, with `bitwarden_answered`.
        #[qinvokable]
        fn bitwarden_passkey(self: Pin<&mut Sioul>, answer: &QString) -> i32;

        /// The vault's logins by site and by user name, for an address (its own
        /// first): {"found": [{"id", "name", "username", "site", "elsewhere"}], "more"} or {"error"};
        /// for a large vault {"later": n}, the answer coming with `bitwarden_found` (sites.rs).
        #[qinvokable]
        fn bitwarden_search(self: Pin<&mut Sioul>, url: &QString, site: &QString, user: &QString) -> QString;

        /// What the vault holds for an address: {"domain", "host", "chosen", "only"} or {"error"} (sites.rs).
        #[qinvokable]
        fn bitwarden_site(self: &Sioul, url: &QString) -> QString;

        /// A computer's Sites page fills one login of the vault into its
        /// page: {"call"}, the whole call that fills it, the same as a
        /// phone's screen runs (sites.rs, `fill_call`: run by the page's
        /// document only at the origin of `url`), or {"error"}.
        #[qinvokable]
        fn bitwarden_fill(self: &Sioul, url: &QString, id: &QString) -> QString;

        /// One login of the vault, for an address: {"username", "password", "code"} or {"error"}.
        #[qinvokable]
        fn bitwarden_login(self: &Sioul, url: &QString, id: &QString) -> QString;

        /// A phone's site screen asks the window for a login (sitefill.rs,
        /// SiteFill.qml): the request waiting, {serial, url, mode ("fill" or
        /// "choose")}, or "" when none.
        #[qinvokable]
        fn site_fill_waiting(self: &Sioul) -> QString;

        /// The login chosen in the window for request `serial`, by its id:
        /// kept for the site as a one-use ticket (never its password), the
        /// site brought back forward.
        #[qinvokable]
        fn site_fill_chosen(self: &Sioul, serial: i32, id: &QString);

        /// Request `serial` cancelled in the window: the site brought back, nothing filled.
        #[qinvokable]
        fn site_fill_cancelled(self: &Sioul, serial: i32);

        /// Contacts on the map: {"allowed", "tiles", "pins", "waiting", "locating"}.
        #[qinvokable]
        fn map_view(self: &Sioul) -> QString;

        /// Allows placing addresses (when `allow`), then places those not asked yet, one a second.
        #[qinvokable]
        fn locate_addresses(self: Pin<&mut Sioul>, allow: bool);

        /// Work time or quiet time again: called each minute; the pages follow when it changes.
        #[qinvokable]
        fn refresh_mode(self: Pin<&mut Sioul>);

        /// Work stays in view for `minutes` more, whatever the hours.
        #[qinvokable]
        fn work_a_while(self: Pin<&mut Sioul>, minutes: i32);

        /// Done for today: the day is closed at once ("Undo" in the status line),
        /// today's tasks flow on, work rests until it comes back. Returns the
        /// screen to show after, as JSON.
        #[qinvokable]
        fn done_for_the_day(self: Pin<&mut Sioul>) -> QString;

        /// The end of the work day ("work") or of the day before sleep
        /// ("night"), or a notice's press for a day ("work:2026-10-14"): the
        /// review's sheet, as JSON, "null" for a day it no longer closes (`reviews::view`).
        #[qinvokable]
        fn day_review(self: &Sioul, kind: &QString) -> QString;

        /// The review kept for `date`, the day its sheet showed, each answer
        /// optional ("" for none); the work day then closed as "Done for
        /// today" when it is still today's: the screen after it, as JSON, else "".
        #[qinvokable]
        fn close_review(self: Pin<&mut Sioul>, kind: &QString, date: &QString, felt: &QString, mix: &QString, memo: &QString) -> QString;

        /// A day's words on the Health page, and today the button to close it (`reviews::line`).
        #[qinvokable]
        fn day_review_line(self: &Sioul, date: &QString) -> QString;

        /// The first step for when work comes back, in your words.
        #[qinvokable]
        fn set_first_step(self: Pin<&mut Sioul>, text: &QString);

        /// The first step put away.
        #[qinvokable]
        fn clear_first_step(self: Pin<&mut Sioul>);

        /// Back to the usual hours: overrides taken off.
        #[qinvokable]
        fn usual_hours(self: Pin<&mut Sioul>);

        /// Work stays in view until tonight, the night's start (part 3 of
        /// "What reaches you": "Work now" gone, its work part here).
        #[qinvokable]
        fn work_until_tonight(self: Pin<&mut Sioul>);

        /// The calendars and task lists asked of their servers now, at most once in five
        /// minutes (`pim::refresh_lists`): a page of lists shown.
        #[qinvokable]
        fn refresh_lists(self: &Sioul);

        /// "Work now": work at once, over a meal, Free time, leisure or admin's hours,
        /// until the time it is pressed in ends (`quiet::work_now_until`); the hours unchanged.
        #[qinvokable]
        fn work_now(self: Pin<&mut Sioul>);

        /// « Je travaille » for a length (the card « Maintenant »): "this-time", "60",
        /// "120" or "tonight" (`statements::WorkFor`), said with Undo; what you said
        /// before replaced. What went wrong, else "" (`pauses::say_work`).
        #[qinvokable]
        fn say_work(self: Pin<&mut Sioul>, length: &QString) -> QString;

        /// Free time on or off (docs/pauses.md, `pauses::set_free`): on, "true"
        /// when a focus session stopped; off, the line said once on the end of work, else "".
        #[qinvokable]
        fn set_free_time(self: Pin<&mut Sioul>, on: bool) -> QString;

        /// "Keep my usual end": today's end of work stays where it was, no reason asked.
        #[qinvokable]
        fn keep_usual_end(self: Pin<&mut Sioul>);

        /// "Nothing at all" for this free time, or the safe list again.
        #[qinvokable]
        fn set_free_nothing(self: Pin<&mut Sioul>, on: bool);

        /// The Pause: it asks nothing; everything held, on every device (`pauses::press`).
        #[qinvokable]
        fn pause_now(self: Pin<&mut Sioul>);

        /// "I'm eating now": `key`'s meal ("" for the one nearest in time) starts now for
        /// its usual length, whatever the clock says; another meal started by hand going on
        /// is put back ("Dinner instead"). Written off the window's thread; what went wrong
        /// is said in the status line, and "" returned (`health::need_said`).
        #[qinvokable]
        fn eat_now(self: Pin<&mut Sioul>, key: &QString) -> QString;

        /// "I've finished": the meal going on ends now, off the window's thread; "" returned
        /// (`health::need_said`).
        #[qinvokable]
        fn done_eating(self: Pin<&mut Sioul>) -> QString;

        /// A task tied « Avant » a meal from its card's line: `key` the meal by its own name
        /// ("meal@2"; "" unties it), `on` its day ("" for each day's, a routine's). Written off
        /// the window's thread; what is refused said in the status line.
        #[qinvokable]
        fn set_task_meal(self: Pin<&mut Sioul>, uid: &QString, key: &QString, on: &QString);

        /// « Cuisiner… » from a meal's menu: `line` made a task tied « Avant » the meal
        /// `key` of `day` ("2026-12-28"), called `name` ("" for its usual name), laid in its
        /// time to get ready (`mealtie`). Written off the window's thread; said in the status line.
        #[qinvokable]
        fn cook_for(self: Pin<&mut Sioul>, day: &QString, key: &QString, name: &QString, line: &QString);

        /// What the person says of the moment (health in the plan): `action` one of "eat",
        /// "finished", "to-bed", "up", "nap", "later", "not-today", "take-back", of the
        /// block `key` ("" for the one the moment names). Written off the window's thread;
        /// what went wrong is said in the status line (`health::need_said`).
        #[qinvokable]
        fn say_need(self: Pin<&mut Sioul>, action: &QString, key: &QString);
        /// A line of the record of sleep changed or deleted from its card
        /// (`sleepnoted::act`: {act, id, field, value, view}), on a thread of its own, with Undo.
        #[qinvokable]
        fn sleep_noted_act(self: Pin<&mut Sioul>, args: &QString);

        /// Back from the pause: the screen after it, as JSON (`pauses::come_back`).
        #[qinvokable]
        fn come_back(self: Pin<&mut Sioul>) -> QString;

        /// Coming back's one offer: tomorrow lighter too.
        #[qinvokable]
        fn lighten_tomorrow(self: Pin<&mut Sioul>);

        /// The last pause's times, forgotten.
        #[qinvokable]
        fn forget_pause(self: Pin<&mut Sioul>);

        /// The pause's screen, as JSON (`pauses::screen`).
        #[qinvokable]
        fn pause_screen(self: &Sioul) -> QString;

        /// The pauses' setup, its do-not-disturb part, as JSON (`pauses::setup`).
        #[qinvokable]
        fn pause_setup(self: &Sioul) -> QString;

        /// A system page the pauses' setup offers ("access", "starred", "plasma": `dnd::open`).
        #[qinvokable]
        fn open_dnd(self: &Sioul, key: &QString);

        /// Do-not-disturb's switch, on every device (`everywhere::toggle`): on for
        /// `minutes` (0: until turned off; -1: until what now is for ends), or off.
        #[qinvokable]
        fn dnd_toggle(self: Pin<&mut Sioul>, on: bool, minutes: i32);

        /// One of the three states pressed here (part 3 of "What reaches
        /// you"; `everywhere::choose`): "reachable" for `length` ("30", "60",
        /// "120", "hours", "tonight", "off"), "usual", or "dnd" for `length`
        /// minutes ("0" until turned off, "-1" until what now is for ends).
        #[qinvokable]
        fn reach_choose(self: Pin<&mut Sioul>, state: &QString, length: &QString);

        /// "Let what your phone holds through", pressed on a computer
        /// (`everywhere::let_through`): the phone lets through what it held
        /// before now, once.
        #[qinvokable]
        fn let_phone_through(self: Pin<&mut Sioul>);

        /// "Let everything through" (docs/do-not-disturb.md): for `minutes`
        /// (0: until you stop it), or stopped (`on` false); on every device,
        /// the tray's menu and the Porch alike (`everywhere::through_pressed`).
        #[qinvokable]
        fn let_everything_through(self: Pin<&mut Sioul>, on: bool, minutes: i32);

        /// Settings ▸ Do not disturb, its own part, as JSON (`everywhere::setup`).
        #[qinvokable]
        fn dnd_setup(self: &Sioul) -> QString;

        /// An action of that tab (`everywhere::change`): the tab again, as JSON.
        #[qinvokable]
        fn dnd_change(self: Pin<&mut Sioul>, verb: &QString, json: &QString) -> QString;

        /// Settings ▸ Other apps, on a phone, as JSON (`appnotes::setup`).
        #[qinvokable]
        fn app_notes_setup(self: &Sioul) -> QString;

        /// A choice of that tab, or one of Android's pages (`appnotes::change`): the tab again, as JSON.
        #[qinvokable]
        fn app_notes_change(self: &Sioul, verb: &QString, json: &QString) -> QString;

        /// Expecting a call, once "Let every call through" (docs/android.md, "Calls"; `calls::press`): on
        /// for `minutes` (0: until turned off), or calls screened again; on every device.
        #[qinvokable]
        fn calls_through(self: Pin<&mut Sioul>, on: bool, minutes: i32);

        /// The Porch's list of calls declined on this phone, as JSON (`calls::view`).
        #[qinvokable]
        fn calls_view(self: &Sioul) -> QString;

        /// An action of that list (`calls::act`): {said, url, shared}, as JSON.
        #[qinvokable]
        fn calls_action(self: Pin<&mut Sioul>, verb: &QString, json: &QString) -> QString;

        /// The same action made on a thread of its own, never the window's (a voicemail's
        /// inboxes read and its sound written out, a number blocked in the settings, Java
        /// asked): answered by `calls_acted(token, answer)`, `calls_action`'s JSON.
        #[qinvokable]
        fn calls_act(self: Pin<&mut Sioul>, token: &QString, verb: &QString, json: &QString);

        /// Settings ▸ Calls, on a phone, as JSON (`calls::setup`).
        #[qinvokable]
        fn calls_setup(self: &Sioul) -> QString;

        /// The phone's messages on your computers (`phonemsgs::call`): "view"
        /// (the Porch's section), "seen", "unseen", "block"; their JSON. The
        /// phone's tab's "setup", "set" and "part" go through `act_off`
        /// ("phone-messages"), off the window's thread.
        #[qinvokable]
        fn phone_messages(self: Pin<&mut Sioul>, verb: &QString, json: &QString) -> QString;

        /// The Porch's notices (`notices::call`): "view" (its sections that
        /// are not mail: the sites', the money's, the letters'), "dismiss",
        /// "read", "done" {kind, ids, targets} ({said, at, mark}), "undo"
        /// {kind, ids, targets, mark, at}; their JSON. The Porch says its words
        /// through `act_off` ("notices") and reads its conflicts through `ask`
        /// ("notices-agenda"), off the window's thread: this door is a stand-in's.
        #[qinvokable]
        fn notices(self: Pin<&mut Sioul>, verb: &QString, json: &QString) -> QString;

        /// texts: read and sent through your phone (`texts::call`): "view",
        /// "conversation", "send", "send-mms", "again", "parts", "media", "save-media", "close",
        /// "unattach", "setup", "ask", "part", "cap", "sending", "limit"; their JSON.
        #[qinvokable]
        fn texts(self: Pin<&mut Sioul>, verb: &QString, json: &QString) -> QString;

        /// texts: the files chosen on the Texts page made fit for one
        /// multimedia message (`texts::attach`: {round, id, phone, sources}),
        /// off the window's thread: `texts_attached` brings them.
        #[qinvokable]
        fn texts_attach(self: Pin<&mut Sioul>, json: &QString);

        /// Settings ▸ What reaches you, as JSON (`reaches::view`): the moment
        /// now in sentences, the presets, a card per time, the matrix's grid.
        #[qinvokable]
        fn reaches_view(self: &Sioul) -> QString;

        /// What the card « Maintenant » asks beside the moment, as JSON (`reaches::now_card`): now
        /// in two sentences, what the phone holds, Expecting a call.
        #[qinvokable]
        fn reach_card(self: &Sioul) -> QString;

        /// A held conversation in that card, on the phone (`verb`: "now", let it
        /// through now; "then", let them through at this time from now on): what to say.
        #[qinvokable]
        fn reach_talk(self: Pin<&mut Sioul>, verb: &QString, key: &QString) -> QString;

        /// What Settings ▸ What reaches you asks (`reaches::act`; `verb`:
        /// "offered", "find", "save", "remove", "start"; `json` its
        /// arguments): its answer as JSON; a change made is said in the
        /// status line with Undo, and every page shown again.
        #[qinvokable]
        fn reaches_act(self: Pin<&mut Sioul>, verb: &QString, json: &QString) -> QString;

        /// How someone reaches you, as JSON (`reaches::person`): a card's file or
        /// UID, or a sender's addresses (a JSON array, or one).
        #[qinvokable]
        fn person_sheet(self: &Sioul, key: &QString, addresses: &QString) -> QString;

        /// A change on a person's sheet (`verb`: "list" or "always"): {sheet, line}, as JSON.
        #[qinvokable]
        fn person_sheet_change(self: Pin<&mut Sioul>, key: &QString, addresses: &QString, verb: &QString, value: &QString) -> QString;

        /// An action of that tab (`calls::setup_change`): the tab again, as JSON.
        #[qinvokable]
        fn calls_setup_change(self: Pin<&mut Sioul>, verb: &QString, json: &QString) -> QString;

        /// The projects, for their list, as JSON.
        #[qinvokable]
        fn project_rows(self: &Sioul) -> QString;

        /// The Projects page's list, by its filter by area: {rows, all, filter}, as JSON.
        #[qinvokable]
        fn projects_page(self: &Sioul) -> QString;

        /// The areas ticked in the projects' filter, the Projects and Time pages'
        /// ("work+leisure", "" for none), kept until the hours change, a day at most.
        #[qinvokable]
        fn tick_project_areas(self: Pin<&mut Sioul>, areas: &QString);

        /// "As the hours say": your ticks in the projects' filter forgotten.
        #[qinvokable]
        fn project_areas_as_hours(self: Pin<&mut Sioul>);

        /// One project's page, as JSON.
        #[qinvokable]
        fn project_page(self: &Sioul, id: &QString) -> QString;

        /// The Projects page, with the project `open` ("" for none), made off
        /// the window's thread (every store may be read: never on the window's
        /// thread, docs/projects.md): `projects_view` follows.
        #[qinvokable]
        fn show_projects_page(self: Pin<&mut Sioul>, open: &QString);

        /// The Time page: "week", "month" or "year" around `anchor` ("2026-10-05"), one project or
        /// all, made off the window's thread: `time_view` follows.
        #[qinvokable]
        fn show_time_page(self: Pin<&mut Sioul>, period: &QString, anchor: &QString, project: &QString);

        /// Settings ▸ Extensions shown: its view now (`extensions`), then the
        /// signed list read off the window's thread (docs/extensions.md).
        #[qinvokable]
        fn extensions_page(self: Pin<&mut Sioul>);

        /// Enable: the extension's file downloaded, checked against the signed list, kept.
        #[qinvokable]
        fn extension_enable(self: Pin<&mut Sioul>, id: &QString);

        /// Sign in…, with what the person chose when the extension asked ("" at first): `extension_choices` may follow.
        #[qinvokable]
        fn extension_sign_in(self: Pin<&mut Sioul>, id: &QString, choice: &QString);

        /// Disable: it no longer runs on this device; its sign-in and agendas stay.
        #[qinvokable]
        fn extension_disable(self: Pin<&mut Sioul>, id: &QString);

        /// Remove: its sign-in forgotten, its file taken out; its agendas kept when `keep_agendas`.
        #[qinvokable]
        fn extension_remove(self: Pin<&mut Sioul>, id: &QString, keep_agendas: bool);

        /// Yes to an update that asks for more than the version in use.
        #[qinvokable]
        fn extension_accept(self: Pin<&mut Sioul>, id: &QString);

        /// The calendar an extension's agenda goes into: `choice` `new:<account>/<name typed>` or `place:<account/id>`.
        #[qinvokable]
        fn extension_calendar(self: Pin<&mut Sioul>, id: &QString, agenda: &QString, choice: &QString);

        /// The address book an extension's set of contacts goes into: `choice` `new:<account>/<name typed>` or `place:<account/id>`.
        #[qinvokable]
        fn extension_book(self: Pin<&mut Sioul>, id: &QString, set: &QString, choice: &QString);

        /// Whether the people of an extension's set are the person's clients: false is « They are not my clients », true takes it back.
        #[qinvokable]
        fn extension_clients(self: Pin<&mut Sioul>, id: &QString, set: &QString, mine: bool);

        /// The task list an extension's set of tasks goes into: `choice` "" (not brought), `new:<account>/<name typed>` or `place:<account/id>`.
        #[qinvokable]
        fn extension_list(self: Pin<&mut Sioul>, id: &QString, set: &QString, choice: &QString);

        /// The bank account card an extension's account goes into: `choice` "" (not taken in), `new:<name typed>` or `place:<card id>`.
        #[qinvokable]
        fn extension_account(self: Pin<&mut Sioul>, id: &QString, set: &QString, choice: &QString);

        /// The sign-in page's word (SignInWindow.qml): the address it returned to, "" when closed.
        #[qinvokable]
        fn sign_in_returned(self: Pin<&mut Sioul>, address: &QString);

        /// A page that came in the sign-in window, or did not (SignInWindow.qml): its host and how long it took, for the connection log.
        #[qinvokable]
        fn sign_in_page_came(self: &Sioul, host: &QString, milliseconds: i32, came: bool);

        /// The credentials form's word (ExtensionSignIn.qml): the values typed, as a JSON object keyed by each field's kind, "" when cancelled.
        #[qinvokable]
        fn extension_credentials(self: Pin<&mut Sioul>, id: &QString, values: &QString);

        /// An extension's Details… (ExtensionLog.qml): the last lines of its log on this device, the newest first, as JSON {title, lines}.
        #[qinvokable]
        fn extension_log(self: &Sioul, id: &QString) -> QString;

        /// Read the list again: the extensions' manifest read now, whatever the daily rhythm; what it found said on the status line.
        #[qinvokable]
        fn extensions_read_list(self: Pin<&mut Sioul>);

        /// Trust this address: the list's address set on this device, shown on the page, trusted here from now on; the list read from it at once.
        #[qinvokable]
        fn extensions_trust_source(self: Pin<&mut Sioul>, address: &QString);

        /// Read the list under an address pasted for a private list (docs/extensions.md, "Private lists"): read for a look alone, nothing taken; the page then says where it comes from and what it offers.
        #[qinvokable]
        fn extensions_list_preview(self: Pin<&mut Sioul>, address: &QString);

        /// Cancel under a pasted private list: nothing kept of it.
        #[qinvokable]
        fn extensions_list_cancel(self: Pin<&mut Sioul>);

        /// Trust this list: the private list the page showed trusted on this device and set in its settings, then every list read.
        #[qinvokable]
        fn extensions_list_trust(self: Pin<&mut Sioul>, address: &QString);

        /// Forget this list: its extensions removed from this device (their contacts and appointments stay), the list no longer trusted here.
        #[qinvokable]
        fn extensions_list_forget(self: Pin<&mut Sioul>, address: &QString);

        /// Update to version …: the newer version the manifest offers an extension, which asks for no more than the one in use.
        #[qinvokable]
        fn extension_update(self: Pin<&mut Sioul>, id: &QString);

        /// Update all: every update offered here taken (the window asked first for those that ask for more).
        #[qinvokable]
        fn extensions_update_all(self: Pin<&mut Sioul>);

        /// Where you stopped, as JSON: {text, when, task, title}; "null" for none.
        #[qinvokable]
        fn stopped(self: &Sioul) -> QString;

        /// A line left on where you stopped (an empty one: done); returns what went wrong, else "".
        #[qinvokable]
        fn set_stopped(self: Pin<&mut Sioul>, text: &QString) -> QString;

        /// The tasks time can be given to, as JSON: the open ones, and `keep`.
        #[qinvokable]
        fn task_choices(self: &Sioul, keep: &QString) -> QString;

        /// "Make the invoice": the draft of a project's unbilled hours (its
        /// draft already there, the time since added), to open in the editor:
        /// {"draft"} or {"error"}.
        #[qinvokable]
        fn make_invoice(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// Money ▸ Invoices: every invoice and draft, by date, filtered (JSON
        /// {client, year, status}): {rows, clients, years, statuses, said, declares}.
        #[qinvokable]
        fn invoices(self: &Sioul, asked: &QString) -> QString;

        /// A draft as the editor shows it, by its id; {"error"} when it is gone.
        #[qinvokable]
        fn invoice_draft(self: &Sioul, id: &QString) -> QString;

        /// A new draft (JSON {client, kind, description, amount, share, of}), made by the forms'
        /// thread, never the window's (`invoices::new_draft`; review 66 R66-7: a contact card's
        /// « Facturer », then « Nouveau ▸ Facture », Invoices' New and Deposit invoice…): told by
        /// `invoice_draft_made` with `token`, {"draft"} or {"error"}.
        #[qinvokable]
        fn make_invoice_draft(self: &Sioul, token: &QString, making: &QString);

        /// The editor left a draft: one made and never written in is taken out.
        #[qinvokable]
        fn leave_invoice_draft(self: Pin<&mut Sioul>, id: &QString);

        /// A draft's revision (its file as kept), to know whether it changed elsewhere.
        #[qinvokable]
        fn invoice_draft_revision(self: &Sioul, id: &QString) -> QString;

        /// An amount typed, read in the window's language (JSON {ok, value, words}).
        #[qinvokable]
        fn read_amount(self: &Sioul, text: &QString, currency: &QString) -> QString;

        /// A draft changed as the editor says (JSON `invoice::edit::Change`),
        /// saved: the draft as the editor shows it, or {"error"}.
        #[qinvokable]
        fn change_invoice_draft(self: Pin<&mut Sioul>, id: &QString, change: &QString) -> QString;

        /// The kind ("business", "consumer", "public") and the country of a
        /// draft's client, written in its profile: the draft as shown, or {"error"}.
        #[qinvokable]
        fn set_invoice_client_traits(self: Pin<&mut Sioul>, id: &QString, kind: &QString, country: &QString) -> QString;

        /// A draft discarded, with Undo; returns what went wrong.
        #[qinvokable]
        fn discard_invoice_draft(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// A draft issued as the editor read it (its `revision`): {"number",
        /// "pdf", "said"}, or {"error"} with "elsewhere" (numbered on another
        /// computer) or "moved" (its file changed since: read it again).
        #[qinvokable]
        fn issue_invoice_draft(self: Pin<&mut Sioul>, id: &QString, revision: &QString) -> QString;

        /// The time set aside in a draft put back in it: the draft as shown, or {"error"}.
        #[qinvokable]
        fn put_back_invoice_time(self: Pin<&mut Sioul>, id: &QString) -> QString;

        /// A number typed that is no money (a quantity, a rate), read in the window's language (JSON {ok, value, words}).
        #[qinvokable]
        fn read_number(self: &Sioul, text: &QString) -> QString;

        /// An issued invoice's pane, by its number; {"error"} when it is gone.
        #[qinvokable]
        fn invoice_shown(self: &Sioul, number: &QString) -> QString;

        /// An external invoice's card (an extension's, issued at a service), by
        /// its address: what the service says, where it stands, its ties and
        /// conflicts, your note (`invoices::external_shown`); {"error"} when it is gone.
        #[qinvokable]
        fn external_invoice_shown(self: &Sioul, address: &QString) -> QString;

        /// An external invoice's PDF copied where your invoices go: {"pdf"} or {"error"}.
        #[qinvokable]
        fn external_invoice_file(self: &Sioul, address: &QString) -> QString;

        /// An act on an external invoice's card, your own fields alone (JSON
        /// {act, value}: `invoices::external_act`), with Undo; returns what went wrong.
        #[qinvokable]
        fn external_invoice_act(self: Pin<&mut Sioul>, address: &QString, act: &QString) -> QString;

        /// "Paid…" (on a credit note, "Paid back…"): JSON {day, means,
        /// amount, reached}, with Undo; returns what went wrong.
        #[qinvokable]
        fn pay_invoice(self: Pin<&mut Sioul>, number: &QString, paying: &QString) -> QString;

        /// What a payment of an invoice in another currency came to in the books'
        /// (`invoices::payment_reached`), with Undo; returns what went wrong.
        #[qinvokable]
        fn payment_reached(self: Pin<&mut Sioul>, number: &QString, payment: &QString, amount: f64) -> QString;

        /// "Credit note…": all its lines (JSON []) or some (their places): {"draft"} or {"error"}.
        #[qinvokable]
        fn credit_invoice(self: Pin<&mut Sioul>, number: &QString, lines: &QString) -> QString;

        /// A deposit invoice's final invoice, deducting it: {"draft"} or {"error"}.
        #[qinvokable]
        fn final_invoice(self: Pin<&mut Sioul>, number: &QString) -> QString;

        /// "Write the mail": a draft to the client with the issued file: {"draft"} or {"error"}.
        #[qinvokable]
        fn write_invoice_mail(self: &Sioul, number: &QString) -> QString;

        /// Settings ▸ Invoices, as JSON (`invoices::settings_view`).
        #[qinvokable]
        fn invoice_settings(self: &Sioul) -> QString;

        /// One of Settings ▸ Invoices' values (its key without `invoice.`,
        /// its value as JSON); returns what went wrong, else "".
        #[qinvokable]
        fn set_invoice_setting(self: Pin<&mut Sioul>, key: &QString, value: &QString) -> QString;

        /// A declaration said made ("Declared") or not, by its key, with Undo; returns what went wrong.
        #[qinvokable]
        fn set_declared(self: Pin<&mut Sioul>, key: &QString, on: bool) -> QString;

        /// Invoices made on this computer from now on; returns what to say.
        #[qinvokable]
        fn take_invoices(self: Pin<&mut Sioul>) -> QString;

        /// An invoice made before, to print again: {"html", "pdf"} or {"error"}.
        #[qinvokable]
        fn invoice_again(self: &Sioul, number: &QString) -> QString;

        /// Something new tied to `from`: "task", "note", "mail"; returns {"uid"}, {"path"}, {"draft"} or {"error"}.
        #[qinvokable]
        fn make_linked(self: Pin<&mut Sioul>, kind: &QString, from: &QString, key: &QString, start: f64) -> QString;

        /// What a card's Add… offers on `source` (JSON {uri, kind, key, title,
        /// …}), from the one table (`sioul_core::adding`): JSON [{kind, uses, words}].
        #[qinvokable]
        fn add_offers(self: &Sioul, source: &QString) -> QString;

        /// What a new `kind` made from `source` starts with, by the same
        /// table: JSON {kind, uses, tie, title, name, address, attachment,
        /// minutes, project, task, client} (`work::add_fill`).
        #[qinvokable]
        fn add_fill(self: &Sioul, kind: &QString, source: &QString) -> QString;

        /// A task from a message. Returns {"uid"} or {"error"}.
        #[qinvokable]
        fn task_from_mail(self: Pin<&mut Sioul>, key: &QString) -> QString;

        /// A note from a message; returns its path.
        #[qinvokable]
        fn note_from_mail(self: Pin<&mut Sioul>, key: &QString) -> QString;

        /// A note for an event's occurrence starting at `start`; returns its path.
        #[qinvokable]
        fn note_from_event(self: Pin<&mut Sioul>, key: &QString, start: f64) -> QString;

        /// A task to prepare an event. Returns {"uid"} or {"error"}.
        #[qinvokable]
        fn task_from_event(self: Pin<&mut Sioul>, key: &QString, start: f64) -> QString;

        /// A task from a note's checkbox line. Returns {"uid"} or {"error"}.
        #[qinvokable]
        fn task_from_line(self: Pin<&mut Sioul>, path: &QString, line: i32) -> QString;

        /// A draft to the people a task involves; returns its id.
        #[qinvokable]
        fn draft_for_task(self: Pin<&mut Sioul>, uid: &QString) -> QString;

        /// A draft sending a note to its event's guests; returns its id.
        #[qinvokable]
        fn mail_note(self: Pin<&mut Sioul>, path: &QString) -> QString;

        /// A page's settings ("porch", "mail", "agenda", "tasks", "notes", "contacts", "sites", "general"), as JSON.
        #[qinvokable]
        fn settings(self: &Sioul, view: &QString) -> QString;

        /// Where a setting lives, by its key: the page whose ⚙ holds it
        /// (`settings::page_of`: "sites"…), or "settings" for Settings, as last
        /// found; "" the first time, the answer then coming by `answered`
        /// (`setting-page <key>`), found off the window's thread (SettingDoor.qml).
        #[qinvokable]
        fn setting_page(self: &Sioul, key: &QString) -> QString;

        /// Changes one setting (its value as JSON); returns what went wrong, else "".
        #[qinvokable]
        fn set_setting(self: Pin<&mut Sioul>, key: &QString, value: &QString) -> QString;

        /// Changes one setting from its row: `shown` the value the row showed,
        /// `value` the new one, both as JSON. A list is the row's change set over
        /// the list as the files hold it now (`settings::change`): an element
        /// another device added meanwhile stays. Returns what went wrong, else "".
        #[qinvokable]
        fn change_setting(self: Pin<&mut Sioul>, key: &QString, shown: &QString, value: &QString) -> QString;

        /// "dark" or "light" when `SIOUL_THEME` forces one, for the window's images; else "" (the setting decides).
        #[qinvokable]
        fn forced_theme(self: &Sioul) -> QString;

        /// The icons in the window's colours, each time these change
        /// (main.qml, its Theme): `dark` as the window draws them, `chosen`
        /// when they are chosen in Sioul rather than the system's (desktop.rs, `follow`).
        #[qinvokable]
        fn follow_icons(self: &Sioul, dark: bool, chosen: bool);

        /// The pages let go and their script memory collected (PageKeeper.qml, `collected`):
        /// the C allocator asked to hand the free pages it keeps back to the system
        /// (`perf::hand_back`), on a thread of its own, never the window's; one at a time.
        #[qinvokable]
        fn hand_back_memory(self: &Sioul);

        /// A notice said as the system's own, its words alone, off the
        /// window's thread: the tray's notice (`tray_notice`) where no tray
        /// shows messages (main.qml).
        #[qinvokable]
        fn plain_notice(self: &Sioul, title: &QString, body: &QString);

        /// `text` put on the system's clipboard (a Copy button: a share's
        /// link, a code, a number); whether the clipboard holds it then, for
        /// the button to say "Copied.".
        #[qinvokable]
        fn copy_text(self: &Sioul, text: &QString) -> bool;

        /// The report of the last time Sioul stopped, named once on the Porch
        /// (CrashCard.qml; docs/crash-log.md): `{"path", "url", "text"}`, or "null".
        #[qinvokable]
        fn crash_report(self: &Sioul) -> QString;

        /// The report seen (its card's ✕): not named again.
        #[qinvokable]
        fn crash_report_seen(self: &Sioul);

        /// The page in view, by its id (main.qml's `pageNames`), for the crash log; never what it shows.
        #[qinvokable]
        fn crash_place(self: &Sioul, page: &QString);

        /// Real time on or off: every folder of every address fetched each minute, nothing else.
        #[qinvokable]
        fn set_realtime_mode(self: Pin<&mut Sioul>, on: bool);

        /// The time zone Sioul shows (`zone::current`), its offset from UTC at
        /// the instant `seconds`, in milliseconds. A JavaScript date's own clock
        /// reads that zone once the instant is moved by it and by JavaScript's
        /// own offset back: `ms + zoneOffset + new Date(ms).getTimezoneOffset()
        /// * 60000`, right whatever zone JavaScript believes it is in.
        #[qinvokable]
        fn zone_offset(self: &Sioul, seconds: f64) -> f64;

        /// A form's time ("2026-11-04T15:30") on the clock `clock` ("" the
        /// time zone shown, "UTC", a zone's name) as Unix seconds; NaN while
        /// it does not read (`agenda::instant_on`).
        #[qinvokable]
        fn wall_instant(self: &Sioul, wall: &QString, clock: &QString) -> f64;

        /// The time zone Sioul shows, by its name: "Europe/Paris", "UTC".
        #[qinvokable]
        fn zone_name(self: &Sioul) -> QString;

        /// The event form's line beside its times on another clock
        /// (`agenda::clock_line`): "15:00 – 16:00 UTC · 16:00 – 17:00 here";
        /// "" on the time zone shown.
        #[qinvokable]
        fn clock_line(self: &Sioul, start: &QString, end: &QString, clock: &QString) -> QString;

        /// The line said where an event's hours are typed when they fall in a
        /// time for you (`for_you::falls_line`): "This falls in your time for
        /// you (18:00 to 19:30)."; "" otherwise. `start` and `end` as the form
        /// gives them, on `clock` ("" the time zone shown).
        #[qinvokable]
        fn for_you_falls(self: &Sioul, start: &QString, end: &QString, clock: &QString) -> QString;

        /// The time zones whose name holds `query`, at most twelve, as a JSON list (`zone::matching`).
        #[qinvokable]
        fn zone_names(self: &Sioul, query: &QString) -> QString;

        /// Recents' picture of Sioul on (`shown`) or kept out while a health
        /// card is open (RecentsGuard.qml): Android 13 and later only
        /// (android/main.cpp); nothing elsewhere.
        #[qinvokable]
        fn recents_picture(self: &Sioul, shown: bool);

        /// Whether the task `uid` is a pharmacy or renewal errand (`health::is_errand`,
        /// as the home card reads it), from the tasks the window has: health, for
        /// the Recents guard. False before the first read.
        #[qinvokable]
        fn is_errand(self: &Sioul, uid: &QString) -> bool;

        /// Images of a phone's screen (`SIOUL_GRAB_PHONE`): its size and its layout.
        #[qinvokable]
        fn grab_phone(self: &Sioul) -> bool;

        /// Which steps the window takes while saving images: `SIOUL_GRAB_STEPS`,
        /// "pages" by default, or "actions" to act on mail and send some (test accounts only).
        #[qinvokable]
        fn grab_steps(self: &Sioul) -> QString;

        /// What the window's thread asked of what Sioul keeps, of the disk and
        /// of the keyring since the start (docs/store.md, "Threads"), as JSON:
        /// `{sealed, opened, kept, looked, written, stat, keyring}`; the step
        /// lists "speed" and "window-reads" say it for each act.
        #[qinvokable]
        fn store_window_reads(self: &Sioul) -> QString;

        /// An answer a page asks, made off the window's thread (`asked.rs`):
        /// the one last made for `kind` asked with `json`, "" the first time;
        /// the new one comes by `answered` when it changed. Kinds:
        /// "notices-view" (the Porch's notices), "notices-agenda" (its agenda's
        /// conflicts as rows, by the overlaps given), "calls-view" (its calls),
        /// "phone-messages-view" (its phone's messages), "holder-questions"
        /// (the agenda's questions of who takes a child's event), "rules-view"
        /// (the Rules page's table, `wiring::view`), "message-start" (the start of
        /// a message's text for its row's tooltip, by its file: `message_start`),
        /// "event-card" (an event's card whole, `agenda::event_card_whole`).
        /// "agenda-list" (the Agenda's « Liste », `thingsearch::agenda_list`).
        /// "day-page" (« La journée »: {date, earlier}, `daypage::view`),
        /// "day-offer" (its buttons' words: {date, words}, `daypage::offers`),
        /// "prepare-sheet" (« Préparer ce qu'il faut »: {for}, `work::prepare_sheet`),
        /// "named-settings" (every setting by its names, for the palette: `settings::index`).
        /// "find-time" (« Trouver un moment… »: {with, minutes, from, to, …}, `together::find_view`).
        /// "card-agendas" (a contact card's calendar lines and the agendas « Lier à… » offers: {uid}, `together::card_view`).
        /// "thing-card" and "new-thing" (a thing's side card, a new one's: {kind, id} or {kind, fill}, `things`).
        /// "client-profile" (a client's profile by a contact's address or a name, one to make
        /// when there is none, with its side card's id or fill: {reference}, `invoices::client_profile`;
        /// "client-open" the same for « Ajouter ▸ Client », a kind of its own).
        /// "person-page" (what a person's side card gathers on their page: {id}, `persons::page`).
        /// "person-card-choices" (the cards a person's page offers to link, by the words typed:
        /// {query}, `persons::card_choices`). "household" (Contacts' « Proches », `persons::household`).
        /// "person-of-card" (the person of the household a contact card is: {uid}, `persons::of_card`).
        /// "contact-move" (what a contact's card moved into another book would lose or change:
        /// {key, book}, `contactcard::move_check`). "supply-card" (a supply's stock, lots, planned
        /// tasks and history for its side card's block: {id}, `supplies::card`).
        /// "contact-mail" ("Their list" for a contact's card, by its file: {key}; who they are,
        /// why, the choices, their addresses and numbers with lists of their own: `senders::person_json`).
        /// "contact-texts" (a contact's conversations of texts by their card's numbers: {uid},
        /// `texts::of_contact`).
        /// "contact-place" (where a contact lives: the first of {addresses} the map placed, as
        /// {address, lat, lon}, else null: `map::first_placed`).
        /// "contact-hours" (an office's hours on its card, by its file: {key}; "null" for a card
        /// gone: `offices::contact_hours`). "persons-made" (the Porch's card of the persons made
        /// from older texts: `[{id, name, from}]`, `[]` none: `persons::made_card`).
        /// The Clients page's (`clientsview`): "clients-view" (its lists), "clients-choices" (whom a
        /// download can be filed with, and their folders), "client-file" (one
        /// client's page: {id}), "client-row" and "client-note" (a record or a note as its form
        /// reads it), "event-records" (the clients' records written on an appointment:
        /// {uri, start}), "clients-search" (every file searched: {words}), "clients-templates" (the
        /// folders and records every file offers), "clients-count-form" (what « Compter » is built
        /// from), "clients-count" (a question answered: {question}), "clients-count-behind" (the
        /// records behind a line of it: {question, key}).
        #[qinvokable]
        fn ask(self: &Sioul, kind: &QString, json: &QString) -> QString;
        /// As `ask`, its answer said by `answered` even when unchanged: a page
        /// that keeps a value asked until a reading made after its write comes
        /// (PendingSettings.qml, review 12 R12-5) is always given that reading.
        #[qinvokable]
        fn ask_said(self: &Sioul, kind: &QString, json: &QString) -> QString;
    }

    #[auto_cxx_name]
    // SAFETY: CXX-Qt makes both sides of these signals and methods from this declaration.
    unsafe extern "RustQt" {
        /// The notification's "copy" button was pressed.
        #[qsignal]
        fn copy_requested(self: Pin<&mut Sioul>, text: QString);

        /// Someone's lists and Always through put back by Undo (a block from
        /// their sheet, review R4): an open sheet reads itself again, each Undo.
        #[qsignal]
        fn person_put_back(self: Pin<&mut Sioul>);

        /// A task put elsewhere in today's order, or not (`move_in_day`): what is said of it, for a screen reader.
        #[qsignal]
        fn day_ordered(self: Pin<&mut Sioul>, said: QString);

        /// A gesture of the day written, or refused (`save_gesture`): the settings read it again.
        #[qsignal]
        fn gestures_saved(self: Pin<&mut Sioul>);

        /// An extension asks the person to choose before its sign-in (a platform): `choices` as JSON [{id, name}].
        #[qsignal]
        fn extension_choices(self: Pin<&mut Sioul>, id: QString, choices: QString);

        /// An answer asked by `ask`, made: its key (the kind, a space and
        /// what was asked of it) and the answer.
        #[qsignal]
        fn answered(self: Pin<&mut Sioul>, key: QString, answer: QString);

        /// A bookmarks' call answered (`bookmarks_call`): its ticket and its answer.
        #[qsignal]
        fn bookmarks_answered(self: Pin<&mut Sioul>, ticket: i32, answer: QString);

        /// The signature's form answered (`signature_call`): its ticket and its answer.
        #[qsignal]
        fn signature_answered(self: Pin<&mut Sioul>, ticket: i32, answer: QString);

        /// One page of the mailbox, as JSON (`mail::page_texts`): its rows from
        /// `start`, whether more follow; sent only when it changed (§6).
        #[qsignal]
        fn mailbox_page(self: Pin<&mut Sioul>, text: QString);

        /// An account was added: the form can be emptied.
        #[qsignal]
        fn account_added(self: Pin<&mut Sioul>);

        /// The chain asked of `uri` with `opened` as asked (`ask_chain`), as JSON (`chain::ChainView`).
        #[qsignal]
        fn chain_ready(self: Pin<&mut Sioul>, uri: QString, opened: QString, json: QString);

        /// A thing's field written from its side card, or put back by its Undo (`token` ""):
        /// {kind, id, field, problem}.
        #[qsignal]
        fn thing_written(self: Pin<&mut Sioul>, token: QString, answer: QString);

        /// A new thing made from its side card (`make_thing`, asked as `token`): {kind, id, uri,
        /// problem}, id "" when nothing was made.
        #[qsignal]
        fn thing_made(self: Pin<&mut Sioul>, token: QString, answer: QString);

        /// A new invoice draft made off the window's thread (`make_invoice_draft`, asked as
        /// `token`): {"draft"} or {"error"}.
        #[qsignal]
        fn invoice_draft_made(self: Pin<&mut Sioul>, token: QString, answer: QString);

        /// A new event made from its card (`make_event`, asked as `token`): its file
        /// (`key`), and what went wrong, "" for nothing (then `key` is "" when nothing was made).
        #[qsignal]
        fn event_made(self: Pin<&mut Sioul>, token: QString, key: QString, problem: QString);

        /// The appointments found for `query` (`ask_appointments`), as `search_things` gives them.
        #[qsignal]
        fn appointments_found(self: Pin<&mut Sioul>, query: QString, json: QString);

        /// An account's password given here: kept (`problem` empty), else why not.
        #[qsignal]
        fn account_password_done(self: Pin<&mut Sioul>, id: QString, problem: QString);

        /// An account's servers corrected (`set_account_servers`; `problem` empty), else why not:
        /// nothing has changed then.
        #[qsignal]
        fn account_servers_done(self: Pin<&mut Sioul>, id: QString, problem: QString);

        /// An account's password not kept because it would go to `named`, which
        /// its dialog did not name (`sioul_sync::bound`): the dialog names it, and
        /// the next OK confirms it.
        #[qsignal]
        fn account_password_server(self: Pin<&mut Sioul>, id: QString, named: QString);

        /// Paper letters were read: the Porch shows them again.
        #[qsignal]
        fn letters_changed(self: Pin<&mut Sioul>);

        /// The persons changed (`changes`): the household, a person's page
        /// and every person chooser read them again.
        #[qsignal]
        fn persons_changed(self: Pin<&mut Sioul>);

        /// Mail's topics changed (`changes`): the topic list, your word on a
        /// message or a sender; Mail ▸ ⚙ ▸ Topics, the Topic filter and menus read them again.
        #[qsignal]
        fn topics_changed(self: Pin<&mut Sioul>);

        /// What the full views' heads show was read again (viewdisplays.rs).
        #[qsignal]
        fn view_displays_changed(self: Pin<&mut Sioul>);

        /// What an agenda is changed (its role, its person, its area; your
        /// availability's share; a calendar made, renamed or removed): Agenda ⚙
        /// and a person's page read it again.
        #[qsignal]
        fn agendas_changed(self: Pin<&mut Sioul>);

        /// A client, its file or the clients' templates changed (`changes`): the Clients page reads them again.
        #[qsignal]
        fn clients_changed(self: Pin<&mut Sioul>);

        /// The papers changed (`changes`): the Papers page and a person's page read them again.
        #[qsignal]
        fn papers_changed(self: Pin<&mut Sioul>);

        /// The supplies or their movements changed (`changes`): the Supplies page and an open card read them again.
        #[qsignal]
        fn supplies_changed(self: Pin<&mut Sioul>);

        /// "Look it up" answered, for an EAN: JSON {name, packaging, picture, source}, {none, line} or {error}.
        #[qsignal]
        fn supply_found(self: Pin<&mut Sioul>, ean: QString, found: QString);

        /// Your rules or what they did changed (`changes`): the Rules page reads them again.
        #[qsignal]
        fn rules_changed(self: Pin<&mut Sioul>);

        /// A model of task saved (`save_rule_model`): the window's token, and JSON {id,
        /// error, choices}: its id and what went wrong ("" when written), with the rule
        /// editor's choices read again on the writer's thread.
        #[qsignal]
        fn rule_model_saved(self: Pin<&mut Sioul>, token: QString, answer: QString);

        /// Money changed (budgets, bank accounts and movements, contracts):
        /// the bank's and the contracts' sections and a person's page read it again.
        #[qsignal]
        fn money_changed(self: Pin<&mut Sioul>);

        /// The projects changed: the Projects and Time pages read them again.
        #[qsignal]
        fn projects_changed(self: Pin<&mut Sioul>);

        /// Drafts, invoices or client profiles changed (`changes`): Money ▸
        /// Invoices, its editor and the Projects page read them again.
        #[qsignal]
        fn invoices_changed(self: Pin<&mut Sioul>);

        /// A task just done, whichever way (a list, its panel, the focus window):
        /// the status line offers "How was it?", quietly.
        #[qsignal]
        fn task_done(self: Pin<&mut Sioul>, uid: QString);

        /// The first run of a routine just taken from the offer, or moved, is on `day`, as
        /// Undo's line `line` says: « Autre jour… » shows beside it while it does.
        #[qsignal]
        fn routine_taken(self: Pin<&mut Sioul>, uid: QString, title: QString, day: QString, line: QString);

        /// The minutes « Fait » says of a task just done (tasks-availability §4.5): measured
        /// by the timer today, else about its estimate (`measured` false); 0 with none. `turn`: a
        /// routine's or its step's, of its turn; else that day's.
        #[qsignal]
        fn done_minutes(self: Pin<&mut Sioul>, uid: QString, minutes: i32, measured: bool, turn: bool);

        /// Items changed (`changes::said_of`, here or in another program,
        /// `changes::arrived_came`), or one that only its own cards show (a
        /// box of a task's notes ticked, `changes::said_item`): `kind` their
        /// kind's id ("calendars", "contacts", "notes"), `keys` their names
        /// as a JSON list (a calendar's item's path and UID, a note's path);
        /// `[]` for every item of the kind (too many to name, or not known).
        /// The cards showing one of them read it again, whatever the lists show.
        #[qsignal]
        fn items_changed(self: Pin<&mut Sioul>, kind: QString, keys: QString);

        /// A change asked of an event from its card (`change_event`) ended: the
        /// file it was asked of, where the event is now (`at`, another file once
        /// it went to another agenda), and what went wrong, "" when it is written.
        #[qsignal]
        fn event_written(self: Pin<&mut Sioul>, key: QString, at: QString, problem: QString);

        /// Settings changed by another program or device (an agent through
        /// `sioul mcp`, the command line, the sharing): `kind` the kind of
        /// what changed ("hours", "looks", "language", "devices", "settings",
        /// and the lists: "accounts", "sites", "topics", "agendas", "mail").
        /// The pages showing settings read them again (`changes::arrived_came`);
        /// the window's own Settings page makes its views again itself.
        #[qsignal]
        fn config_changed(self: Pin<&mut Sioul>, kind: QString);

        /// A change of a setting asked from the window (`change_setting`), now
        /// written by the settings' writer: its key, and what went wrong ("" when
        /// written). The rows that asked read again then, or say the problem.
        #[qsignal]
        fn setting_written(self: Pin<&mut Sioul>, key: QString, problem: QString);

        /// Your other devices' changes written here by the sharing: the stores
        /// written, one per line ("data/time/", "state/health-state.toml"…), for
        /// the pages that show them to read again.
        #[qsignal]
        fn shared_in(self: Pin<&mut Sioul>, stores: QString);

        /// The versions kept, listed (`share_history`), as JSON.
        #[qsignal]
        fn share_listed(self: Pin<&mut Sioul>, versions: QString);

        /// A version put back (`share_put_back`): what went wrong, else "".
        #[qsignal]
        fn share_put_back_done(self: Pin<&mut Sioul>, problem: QString);

        /// Notes or papers held put back (`share_put_back_withheld`): what went wrong, else "".
        #[qsignal]
        fn share_withheld_back(self: Pin<&mut Sioul>, problem: QString);

        /// A sharing's act asked by `share_act` made: its token, what went wrong ("" for nothing).
        #[qsignal]
        fn share_acted(self: Pin<&mut Sioul>, token: QString, problem: QString);

        /// A message opened (`opened`) marked: read here only (true), or read everywhere.
        #[qsignal]
        fn message_opened(self: Pin<&mut Sioul>, key: QString, here_only: bool);

        /// A note asked by `make_note` made: its token, its path ("" when it was not made).
        #[qsignal]
        fn note_made(self: Pin<&mut Sioul>, token: QString, path: QString);

        /// The contacts' import asked by `run_contacts_import` started ("") or why not (said in
        /// the status line too).
        #[qsignal]
        fn contacts_import_ran(self: Pin<&mut Sioul>, problem: QString);

        /// A calls' action asked by `calls_act` made: its token, its answer ({said, url, shared}).
        #[qsignal]
        fn calls_acted(self: Pin<&mut Sioul>, token: QString, answer: QString);

        /// An act asked by `act_off` made: its token, its answer (JSON, as the act's old door's).
        #[qsignal]
        fn acted_off(self: Pin<&mut Sioul>, token: QString, answer: QString);

        /// The days' file set aside (`share_set_aside_days`): what is said of it.
        #[qsignal]
        fn share_days_taken_back(self: Pin<&mut Sioul>, said: QString);

        /// What switching Notes or Papers on would send (`share_estimate`), as JSON {"part", "text"}.
        #[qsignal]
        fn share_estimated(self: Pin<&mut Sioul>, estimate: QString);

        /// The files chosen on the Texts page made fit (`texts_attach`), as
        /// JSON {round, media, said, limit, max}.
        #[qsignal]
        fn texts_attached(self: Pin<&mut Sioul>, attached: QString);

        /// The spam filter's training moved on, or ended: its state, as `spam_status` gives it.
        #[qsignal]
        fn spam_changed(self: Pin<&mut Sioul>, status: QString);

        /// An agenda's sharing as its server answered (part 5, `servers::sharing`): its
        /// place ("availability" for your availability's), JSON {line, people, link, links, note, said, problem}.
        #[qsignal]
        fn agenda_shared(self: Pin<&mut Sioul>, id: QString, answer: QString);

        /// An address book's sharing as its server answered (`addressbooks::sharing`): its
        /// place, JSON {line, sharer, people, problem}.
        #[qsignal]
        fn book_shared(self: Pin<&mut Sioul>, place: QString, answer: QString);

        /// What "Try it" or the mail filters' preview found, as JSON {kind, text, lines, count}.
        #[qsignal]
        fn mail_filters_found(self: Pin<&mut Sioul>, found: QString);

        /// The lists of the mail you called spam, as JSON (`leave::Found`).
        #[qsignal]
        fn leave_spam_found(self: Pin<&mut Sioul>, found: QString);

        /// What a rule would have done in the last 30 days, as JSON {asked, count, text, lines, past}.
        #[qsignal]
        fn rules_previewed(self: Pin<&mut Sioul>, found: QString);

        /// What "Add a rule…" offers to start from, as JSON {messages, presets}.
        #[qsignal]
        fn rules_starts_found(self: Pin<&mut Sioul>, found: QString);

        /// A message read for the reading pane (`read_message`): its key, the
        /// message laid out for reading as JSON (`view::MessageView`; empty
        /// if it cannot be read), and the invitation it carries (JSON; empty
        /// when none).
        #[qsignal]
        fn message_read(self: Pin<&mut Sioul>, key: QString, reading: QString, invitation: QString);

        /// The opener's answer (`find_message`) to `ticket`, as JSON
        /// (`openmail::Answer`): "asking" while the servers are asked, then
        /// where the message is, or why it does not open.
        #[qsignal]
        fn message_found(self: Pin<&mut Sioul>, ticket: i32, answer: QString);

        /// Messages Sioul moved whose files followed them into their new
        /// folders (the unified mailbox's part 3): JSON [[before, after], …],
        /// so that a message open stays open on its file now.
        #[qsignal]
        fn mail_moved(self: Pin<&mut Sioul>, moves: QString);

        /// Sharing through a folder Sioul keeps in step with a server itself
        /// (`start_sharing_on_server`): "" when it started, else why not.
        #[qsignal]
        fn share_started(self: Pin<&mut Sioul>, problem: QString);

        /// A sign-in or a join moved on (`join`): `join_status` says where it stands.
        #[qsignal]
        fn join_changed(self: Pin<&mut Sioul>);

        /// Something to show, the window brought forward: a notice's thing, by
        /// its address (`uri`, `kind` ""; `key` the hint where it was last
        /// seen: main.qml's `open`, docs/notifications.md), or a link's or a
        /// setting's by its kind ("task", "settings:attention").
        #[qsignal]
        fn reminder_opened(self: Pin<&mut Sioul>, kind: QString, uri: QString, key: QString);

        /// On Windows, a notice with something to open, said through Sioul's
        /// icon in the tray (main.qml, Tray.qml): a click on it opens its
        /// thing, by its address and hint, as `reminder_opened` does (tell.rs).
        #[qsignal]
        fn tray_notice(self: Pin<&mut Sioul>, title: QString, body: QString, address: QString, hint: QString);

        /// An attachment passed the antivirus: the desktop opens it.
        #[qsignal]
        fn open_url(self: Pin<&mut Sioul>, url: QString);

        /// Microsoft's page signed in another login than the address given,
        /// and only that login's mailbox opened: the form asks, naming both,
        /// before anything is kept (`answer_microsoft`).
        #[qsignal]
        fn microsoft_question(self: Pin<&mut Sioul>, question: QString);

        /// The attachment was not checked (no antivirus found, none answered,
        /// larger than it scans): the window asks once, in the words given
        /// (`attachments::decide`), before opening or saving it unchecked.
        #[qsignal]
        fn scan_unavailable(self: Pin<&mut Sioul>, key: QString, index: i32, what: i32, name: QString, question: QString, action: QString);

        /// An attachment was kept in the papers wallet: the form, to say what
        /// it is; the paper is tied to its message (`source`, its address) once saved.
        #[qsignal]
        fn paper_kept(self: Pin<&mut Sioul>, file: QString, title: QString, kind: QString, source: QString);

        /// A file a site offered is placed (`downloads::done`): its held
        /// folder, its place, and the paper's, the letter's or the attachment's id;
        /// said again without a place once a client's file can no longer be undone.
        #[qsignal]
        fn download_filed(self: Pin<&mut Sioul>, hold: QString, place: QString, id: QString);

        /// A place refused a file that came whole (full, closed, not its type), or
        /// « Annuler » took it out of a client's file (no problem): it stays held,
        /// and its card asks again, saying why.
        #[qsignal]
        fn download_refused(self: Pin<&mut Sioul>, hold: QString, problem: QString);

        /// A draft's window opens again: "Undo" after sending or discarding.
        /// Also a new draft handed by another application (`outside`).
        #[qsignal]
        fn compose_requested(self: Pin<&mut Sioul>, id: QString);

        /// A calendar file opened in Sioul (`calendarfile`): its dialog
        /// shows `view` (JSON: its events, why it does not open, the
        /// calendars, the categories in use).
        #[qsignal]
        fn calendar_file_opened(self: Pin<&mut Sioul>, view: QString);

        /// Files shared from another application came for draft `id`
        /// (`outside`): its window reads its attachments again and says `line`,
        /// a problem when some did not come.
        #[qsignal]
        fn draft_files_arrived(self: Pin<&mut Sioul>, id: QString, line: QString, problem: bool);

        /// Something asked of draft `id` was written by the drafts' writer:
        /// `what` is "saved", "attached" or "detached"; `line` what its window
        /// says ("Saved at 14:02", or what went wrong: `problem`), "" for nothing.
        #[qsignal]
        fn draft_written(self: Pin<&mut Sioul>, id: QString, what: QString, line: QString, problem: bool);

        /// Keys were found or made: windows showing them read them again.
        #[qsignal]
        fn keys_changed(self: Pin<&mut Sioul>);

        /// What a security key's band shows now, as JSON {state, line, tries,
        /// warm, action}: for `context`, a draft's id, a message's key, or "setup".
        #[qsignal]
        fn security_key_changed(self: Pin<&mut Sioul>, context: QString, state: QString);

        /// A tie was made or undone: what shows ties reads them again.
        #[qsignal]
        fn links_changed(self: Pin<&mut Sioul>);

        /// What things are tied to may read otherwise now: a new reading of
        /// everything published with the plan, the tie index of the reading
        /// made, or a store the index reads changed. The lists of ties on the
        /// cards (RelatedList.qml) ask again. Said whatever the Tasks page's
        /// JSON says: a task made while a filter hides every task changes
        /// nothing there, and its card still had to read its ties (12 December 2026).
        #[qsignal]
        fn ties_read(self: Pin<&mut Sioul>);

        /// Addresses were placed on the map.
        #[qsignal]
        fn places_changed(self: Pin<&mut Sioul>);

        /// « Chercher un lieu » answered (`placesearch`): JSON with its `kind`.
        #[qsignal]
        fn place_search_said(self: Pin<&mut Sioul>, said: QString);

        /// A card's hours were looked up (`offices::look_up`): its key, and
        /// JSON {found: [{source, name, address, phone, hours, note, lines, source_name}], failed: [sentence], offline}.
        #[qsignal]
        fn hours_found(self: Pin<&mut Sioul>, key: QString, found: QString);

        /// Addresses suggested for what was typed in a place (`eventplace::suggest`):
        /// JSON {used: [label], found: [{label, lat, lon}], service}.
        #[qsignal]
        fn addresses_suggested(self: Pin<&mut Sioul>, typed: QString, suggested: QString);

        /// A site notified something, or was seen.
        #[qsignal]
        fn sites_changed(self: Pin<&mut Sioul>);

        /// A site checked from Sioul's own network door (`site_check`): its id,
        /// and JSON {status, service, update}, or {problem: true} for a site not
        /// reached (`sites::checked_answer`).
        #[qsignal]
        fn site_checked(self: Pin<&mut Sioul>, id: QString, answer: QString);

        /// The sites kept in the browser on this device (`sites_outside`,
        /// `set_site_outside`): JSON {kept: {id: engine}, problem}.
        #[qsignal]
        fn sites_outside_said(self: Pin<&mut Sioul>, said: QString);

        /// A large vault's search, done off the window's thread: its ticket and its answer (`bitwarden_search`).
        #[qsignal]
        fn bitwarden_found(self: Pin<&mut Sioul>, ticket: i32, found: QString);

        /// Bitwarden's server answered, off the window's thread: the ticket an
        /// unlock, a passkey or a code's sending gave, and its answer.
        #[qsignal]
        fn bitwarden_answered(self: Pin<&mut Sioul>, ticket: i32, answer: QString);

        /// The vault was locked: by Lock, or after its time without use. What
        /// still holds something of it lets it go (VaultHeld.qml, the choosers'
        /// lists, the password manager's card).
        #[qsignal]
        fn bitwarden_locked(self: Pin<&mut Sioul>);

        /// A phone's site screen asked the window for a login: the request
        /// is read with `site_fill_waiting` (sitefill.rs, SiteFill.qml).
        #[qsignal]
        fn site_fill_asked(self: Pin<&mut Sioul>);

        /// An account chosen among the phone's: its name (an address, usually) and its kind
        /// ("com.google", "e.foundation.webdav.eelo"…); both empty when none was.
        #[qsignal]
        fn phone_account_chosen(self: Pin<&mut Sioul>, name: QString, kind: QString);
    }

    impl cxx_qt::Threading for Sioul {}
}

use qobject::Sioul;
pub(crate) type QtThread = cxx_qt::CxxQtThread<Sioul>;

/// A press that writes the days' file (a meal or a nap moved, had, made the
/// usual one, skipped, changed; the needs saved), on a thread of its own, never
/// the window's (the owner's rule of 15 December 2026; format-4 design F-3):
/// the invokable returns "" at once, the plan and the Health page are made again
/// after the write, and what went wrong is said in the status line, as for
/// « I'm eating now » (`eat_now`). One worker takes them in the order they came,
/// never two at once: two drags of one block, or the needs saved twice, land in
/// the order pressed (review 95 D-5).
fn days_job(qt: QtThread, shared: Arc<Shared>, write: impl FnOnce(&QtThread, &Arc<Shared>) -> String + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    static DAYS_WORKER: OnceLock<Mutex<std::sync::mpsc::Sender<Job>>> = OnceLock::new();
    let worker = DAYS_WORKER.get_or_init(|| {
        let (queue, jobs) = std::sync::mpsc::channel::<Job>();
        crate::spawn_named("days", move || {
            for job in jobs {
                job();
            }
        });
        Mutex::new(queue)
    });
    let job: Job = Box::new(move || {
        let problem = write(&qt, &shared);
        work::show_work(&qt, &shared);
        crate::health::show_health(&qt, &shared);
        if !problem.is_empty() {
            set_status(&qt, problem);
        }
    });
    let _ = worker.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send(job);
}

/// Android: the window waiting for the phone's account chooser to answer.
#[cfg(target_os = "android")]
static PHONE_CHOOSER: std::sync::Mutex<Option<QtThread>> = std::sync::Mutex::new(None);

#[cfg(target_os = "android")]
// SAFETY: declared as android/main.cpp defines them: extern "C", the same types.
unsafe extern "C" {
    /// Opens Android's chooser of the phone's accounts (android/main.cpp).
    fn sioul_android_choose_account();
    /// Whether Sioul may reach your files by their path ("All files access").
    fn sioul_android_files_access() -> bool;
    /// Android's own switch for it.
    fn sioul_android_ask_files_access();
    /// Recents' picture of Sioul on or off (Android 13 and later; nothing before).
    fn sioul_android_recents_picture(shown: bool);
    /// A sync app asked to look for changes now: an explicit broadcast to its
    /// receiver, nothing when it is not installed (android/main.cpp).
    pub(crate) fn sioul_android_broadcast(package: *const std::ffi::c_char, receiver: *const std::ffi::c_char, action: *const std::ffi::c_char);
}

/// Android: the account chosen in the phone's chooser, or two empty texts
/// when none was; called by android/main.cpp, on Android's thread.
///
/// # Safety
/// `name` and `kind` are null, or zero-terminated UTF-8 texts valid for the call.
#[cfg(target_os = "android")]
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_android_account_chosen(name: *const std::ffi::c_char, kind: *const std::ffi::c_char) {
    // SAFETY: as the caller promises.
    let read = |text: *const std::ffi::c_char| if text.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(text) }.to_string_lossy().into_owned() };
    let (name, kind) = (read(name), read(kind));
    let waiting = PHONE_CHOOSER.lock().ok().and_then(|mut w| w.take());
    if let Some(qt) = waiting {
        let _ = qt.queue(move |mut sioul| sioul.as_mut().phone_account_chosen(QString::from(&name), QString::from(&kind)));
    }
}

#[derive(Default)]
pub struct SioulRust {
    porch: QString,
    budgets: QString,
    accounts: QString,
    blocked: QString,
    status: QString,
    status_background: QString,
    unreadable_answer: QString,
    synced: QString,
    busy: bool,
    found: QString,
    scouted: QString,
    scouting: bool,
    form_error: QString,
    form_busy: bool,
    mail_accounts: QString,
    mail_folder: QString,
    drafts: QString,
    mail_search: QString,
    undo_line: QString,
    money_mail: QString,
    contacts: QString,
    contacts_batch: QString,
    contacts_import: QString,
    contacts_batches: QString,
    duplicates: QString,
    agenda: QString,
    overlaps: QString,
    replan_due: bool,
    health_view: QString,
    missed_view: QString,
    needs_view: QString,
    dose_marks: QString,
    dose_read_at: f64,
    dose_cards: QString,
    tasks: QString,
    task_saves: QString,
    notes: QString,
    focus_session: QString,
    reading: QString,
    features: QString,
    notes_folder: QString,
    storage_move: QString,
    device_kind: QString,
    telephony: bool,
    keyboard: bool,
    keyboard_room: i32,
    tag_looks: QString,
    realtime: bool,
    away: bool,
    mode: QString,
    forecast: QString,
    places_found: QString,
    topic_groups: QString,
    time_view: QString,
    projects_view: QString,
    extensions: QString,
    sign_in_page: QString,
    extension_sign_in_form: QString,
    shared: WindowShared,
}

/// What the background threads and the window share.
#[derive(Default)]
pub(crate) struct Shared {
    /// Where what does not work is filed, from any thread (`issues`, docs/issues.md).
    pub(crate) issues: sioul_core::issues::Issues,
    /// How many turns each template had, by UID (`work::template_uses`), kept by the
    /// plan's job for the new-task line's offers (TODO 15z).
    pub(crate) template_uses: Mutex<BTreeMap<String, usize>>,
    /// A pass of your rules over tasks and events runs (`arrivals::items_tick`):
    /// one at a time, the next minute's waits for none.
    pub(crate) items_pass: std::sync::atomic::AtomicBool,
    /// Settings ▸ Extensions' choices of a calendar, an address book or a
    /// task list, made off the window's thread one after the other
    /// (`extensions::Choices`).
    pub(crate) extension_choices: crate::extensions::Choices,
    /// The last "I'm eating now" pressed here, for "Dinner instead" to put
    /// back the meal it started (`health::eat_now`): in memory only.
    pub(crate) meal_pressed: Mutex<Option<crate::health::MealPressed>>,
    /// How the watchers' fetches went, and what they fetched while another
    /// device sorted it, for the sorting of new mail (`sorting`): in memory only.
    pub(crate) sorting: Mutex<crate::sorting::Here>,
    /// A sealing being prepared on the store's page (storesettings.rs): in memory only, none on the disk.
    pub(crate) store_sealing: Mutex<Option<sioul_sync::storekey::Prepared>>,
    /// A new recovery code shown on the store's page, kept only once said kept (storesettings.rs).
    pub(crate) store_new_code: Mutex<Option<sioul_sync::storekey::NewCode>>,
    /// "Show all mail now" (once "Open it anyway"), until "Done for now": a
    /// look on this device at every lane and address, at any hour, which
    /// tells nothing.
    opened_anyway: AtomicBool,
    /// Reachable at the last look (part 3 of "What reaches you"): the Porch
    /// open with every lane and address, new mail told, mail looked for every
    /// minute (`follow_reachable`).
    pub(crate) reachable: AtomicBool,
    /// Per account, the last thing its watcher said, whether it is a problem,
    /// and whether that problem lasts until something is corrected
    /// (`SyncError::is_lasting`: the warm dot on Accounts counts those). An
    /// account switched off says none (`forget_said`).
    pub(crate) statuses: Mutex<BTreeMap<String, (String, bool, bool)>>,
    /// Per account and side ("mail", "dav": its calendars and contacts), the
    /// line its last report said (`said_before`): what one side's report that
    /// went through takes out of the title bar is its own side's problem,
    /// never the other's (`problem_over`).
    pub(crate) sync_lines: Mutex<BTreeMap<(String, &'static str), String>>,
    /// Per account, what its last sync of calendars said went wrong: the whole
    /// account, or some of its calendars alone (`busytime::DavSaid`, `pim::reported`).
    pub(crate) dav_said: Mutex<BTreeMap<String, crate::busytime::DavSaid>>,
    /// What « Sync now » asked and which accounts answered it (`SyncAsked`).
    pub(crate) sync_asked: Mutex<SyncAsked>,
    /// The refresh of everything under way, and what it still waits for (`refresh`).
    pub(crate) refresh: crate::refresh::Refresh,
    /// The people's pictures as known, and when they were read (`faces::faces`).
    pub(crate) faces: Mutex<Option<(std::time::Instant, Arc<sioul_core::faces::Faces>)>>,
    /// The addresses whose picture the web is asked for at the next tick
    /// (`faces::tick`), each with the file of a verified message of theirs
    /// ("" for none), whose links may stand for a site without an icon.
    pub(crate) faces_wanted: Mutex<BTreeMap<String, String>>,
    /// A run of pictures being asked of the web (`faces::drain`).
    pub(crate) faces_fetching: AtomicBool,
    /// The C allocator being asked to hand freed memory back (`hand_back_memory`): one at a time.
    pub(crate) handing_back: AtomicBool,
    /// The domains being asked of the web for their icon now, each by one address alone.
    pub(crate) faces_asking: Mutex<BTreeSet<String>>,
    /// The addresses whose asking stopped short, and when: they rest a while (`faces::REST`).
    pub(crate) faces_rested: Mutex<BTreeMap<String, std::time::Instant>>,
    /// Accounts whose password is wanted: none here yet, or refused (`SyncError::wants_password`).
    pub(crate) password_wanted: Mutex<BTreeSet<String>>,
    /// Per account, the newest message the window shows: what "Done for now" closes.
    shown: Mutex<BTreeMap<String, ImapOrigin>>,
    /// The running watchers.
    pub(crate) watchers: Mutex<BTreeMap<String, Arc<Control>>>,
    /// Accounts being removed, their mail deleted on a thread (`outlook::remove`):
    /// no watcher starts for them meanwhile.
    pub(crate) removing: Mutex<BTreeSet<String>>,
    /// Accounts whose provider id was looked for this session.
    learned: Mutex<BTreeSet<String>>,
    /// Views are computed on threads and may finish out of order: only the newest is shown.
    generation: AtomicU64,
    shown_generation: AtomicU64,
    /// Attachments the antivirus found clean this session, by content.
    clean: Mutex<BTreeSet<u64>>,
    /// The folder the mail page shows.
    pub(crate) open_folder: Mutex<Option<mail::OpenFolder>>,
    /// What the mailbox shows, while Mail shows it (`mailbox::Ask`); none otherwise.
    pub(crate) open_mailbox: Mutex<Option<sioul_core::mailbox::Ask>>,
    /// The mailbox's pages as last given to the window, by place (`mail::changed_pages`).
    pub(crate) mailbox_pages: Mutex<Vec<String>>,
    /// When the other folders' round was last asked for the mailbox (`bring_folders`).
    pub(crate) folders_asked: Mutex<Option<std::time::Instant>>,
    /// What waits ten seconds for "Undo".
    pub(crate) pending: Mutex<Vec<Arc<mail::Pending>>>,
    pub(crate) mail_generation: AtomicU64,
    pub(crate) mail_shown_generation: AtomicU64,
    /// When the status line last said a line through `tell` (what became of
    /// something you did, mostly): a sync's line gives way to it for a while
    /// where `held` says so.
    said_at: Mutex<Option<std::time::Instant>>,
    /// The contacts' search and the agenda's days.
    pub(crate) pim: Mutex<pim::PimState>,
    pub(crate) pim_generation: AtomicU64,
    pub(crate) pim_shown_generation: AtomicU64,
    /// When the agenda, the contacts and the tasks were last asked to be made
    /// again (`changes::Asked`): a change said before is shown already.
    pub(crate) asked: crate::changes::Asked,
    /// The tasks, events, contacts and notes written by a writer that made no
    /// view again (a rule, an upkeep, the sync), gathered for one remake (`changes::settle`).
    pub(crate) settle: Mutex<crate::changes::Settle>,
    /// Items said changed, waiting for the window's thread to tell their cards (`changes::items_heard`).
    pub(crate) items_said: Mutex<crate::changes::ItemsSaid>,
    /// The items' names told lately, with when (ms): another program's change on the disk
    /// is never one of Sioul's own writes said again (`changes::disk_arrived`).
    pub(crate) said_here: Mutex<crate::changes::SaidHere>,
    /// The running syncs of contacts and calendars, by account.
    pub(crate) dav_watchers: Mutex<BTreeMap<String, Arc<Control>>>,
    /// The task and notes pages' choices.
    pub(crate) work: Mutex<work::WorkState>,
    /// Their writer: each change written within a second off the window's
    /// thread, at once when Sioul goes away (`viewstate`).
    pub(crate) view_writer: crate::viewstate::Writer,
    /// The settings' writer: each change asked from the window written by its
    /// own thread, in order, the window never waiting (`settingswriter`).
    pub(crate) settings_writer: crate::settingswriter::Writer,
    /// The drafts' writer: what the writing window saves, attaches, takes off
    /// and closes, and what other applications handed, written by its own
    /// thread, in order, the window never waiting (`draftswriter`).
    pub(crate) drafts_writer: crate::draftswriter::Writer,
    /// Health switched off and Android's dose alarms handed as none since (`health::tick`):
    /// once per switch off (review 16 R16-2).
    pub(crate) health_off_handed: std::sync::atomic::AtomicBool,
    /// The event card's writes, one after the other by their own thread (`eventwrites`).
    pub(crate) event_writes: crate::eventwrites::Queue,
    /// A task's writes (a tick, a form's save, a new task…), one queue written by its own
    /// thread, what waits kept on disk (`taskwrites`); never a static.
    pub(crate) task_writes: crate::taskwrites::Writes,
    /// The side cards' writes (`things`: a field changed, a thing made or removed, their
    /// Undo), written by their own thread in the order asked, the window told when each is
    /// written (`thing_written`, `thing_made`); never on its thread.
    pub(crate) form_writes: crate::eventwrites::Queue,
    /// Every Undo's putting back (`mail::undo`: a change in effect, a note out of the
    /// trash, the day's state, mail left where it is), one after the other in the order
    /// pressed, by its own thread, never the window's (the owner's rule of 15 December 2026).
    pub(crate) undo_writes: crate::eventwrites::Queue,
    /// The Porch's and the mailbox's acts (a message marked, moved, archived, a sender's
    /// standing, the Porch's Done), one after the other in the order pressed, by their own
    /// thread, never the window's (`Sioul::mail_act`; I/O audit #8).
    pub(crate) mail_acts: crate::eventwrites::Queue,
    /// Settings ▸ Sharing's acts that wait for the exchange running (`Sioul::share_act`), one
    /// after the other, by their own thread, never the window's (I/O audit #10).
    pub(crate) share_acts: crate::eventwrites::Queue,
    /// The sharing acts' answers a host heard and says right under the control that asked (the
    /// Porch's withheld card: `Sioul::share_heard`, called during `share_acted`): taken out as the
    /// signal returns, so the status line says every other one (R97-13, review 100 R100-1).
    pub(crate) share_heard: Mutex<BTreeSet<String>>,
    /// The taps of Sioul's notices and of the home screen's card taken as the window comes back
    /// or starts (`Sioul::take_taps`), one taking after the other, by their own thread, never
    /// the window's (I/O audit #11).
    pub(crate) taps: crate::eventwrites::Queue,
    /// The ids those writes moved (a contact's book, a stretch's start), for a change sent before
    /// its card heard the move (`things::Moved`, review 79 R79-1): touched by their thread alone.
    pub(crate) form_moved: Mutex<crate::things::Moved>,
    /// The last "Call back…" pressed, its card and when: a second press within a second makes
    /// nothing (`offices::call_back_now`).
    pub(crate) call_back_last: Mutex<Option<(String, std::time::Instant)>>,
    pub(crate) work_generation: AtomicU64,
    pub(crate) work_shown_generation: AtomicU64,
    /// Each time the time running was shown at once (`work::focus_said`): a
    /// plan read before it never sets the focus window back to what it read.
    pub(crate) focus_said: AtomicU64,
    /// Everything links reach, read after the last change.
    pub(crate) loaded: Mutex<Option<Arc<sioul_core::links::Loaded>>>,
    /// What links reach and the tie index, kept between changes and updated
    /// from what changed (`sioul_core::kept`, docs/database.md "The local
    /// index"): locked by the threads that read for the pages, never by the
    /// window's own, which reads the `Arc`s it gives (`loaded`, `ties`).
    pub(crate) kept: Mutex<sioul_core::kept::Kept>,
    /// What was said changed since the kept reading was last updated
    /// (`changes::listen`, the exchange's files, Sioul back in front): held
    /// only to add to it or take it, never while anything is read.
    pub(crate) told: Mutex<sioul_core::kept::Told>,
    /// The reading was made from the copy the last run kept: the re-plan
    /// that showed it asks a look at every file next (`work::read_loaded`).
    pub(crate) kept_look_due: AtomicBool,
    /// Sioul is closing (`flush` has begun): the configuration's listener adds no font any
    /// more (`changes::settings_arrived`, `face_ready`), the application soon gone.
    pub(crate) closing: AtomicBool,
    /// An update asked a look at the notes (`work::read_loaded`), made after
    /// the re-plan on a thread of its own; and whether one runs now.
    pub(crate) notes_check_due: AtomicBool,
    pub(crate) notes_checking: AtomicBool,
    /// The window's watch answers for the notes (`changes::watch`): every
    /// folder of the notes watched by inotify, each listed again when the
    /// window comes back; what another program writes there is named. Written
    /// by the watch's thread, read by each update (`sioul_core::kept::Kept::notes_watched`):
    /// a look at everything then walks no note (item 16).
    pub(crate) notes_watched: AtomicBool,
    /// The last read of everything, kept when the cache is emptied: what the
    /// window's thread is given meanwhile (`work::loaded`), never read there again.
    pub(crate) loaded_last: Mutex<Option<Arc<sioul_core::links::Loaded>>>,
    /// Whose stocks the person keeps (`supplies::Stocks`, F6 of shared-supplies):
    /// read off the window's thread after each re-plan (`supplies::upkeep`), what
    /// the Supplies page and card read on the window's thread; none before the first.
    pub(crate) stocks: Mutex<Option<sioul_core::supplies::Stocks>>,
    /// The tasks whose notes a tick wrote since the plan shown read them
    /// (`work::check_written`), with the count of writes then
    /// (`timeline::written`): what shows their notes from that read reads
    /// them from their files (`work::fresher_notes`); forgotten once a plan
    /// read after them is published.
    pub(crate) ticked: Mutex<BTreeMap<String, u64>>,
    /// The tie index of that reading (`ties::Built`), made on a worker thread
    /// the first time a page asks (`work::ties_made`); dropped when what it
    /// reads beyond it changes (persons, papers, letters, money, agendas,
    /// sites: `changes::listen`). Never written anywhere.
    pub(crate) ties: Mutex<Option<(std::sync::Weak<sioul_core::links::Loaded>, Arc<sioul_core::ties::Built>)>>,
    /// The job that makes it (`work::make_ties`), one run for every list
    /// that asked meanwhile, and the word it tells them once it is made.
    pub(crate) ties_job: Job,
    pub(crate) ties_told: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// Real time: every folder each minute.
    pub(crate) realtime: AtomicBool,
    /// When Real time ends by itself at the latest (Unix seconds; 0 none:
    /// `everywhere::realtime_ends`), and the hours it was ticked in
    /// (`everywhere::realtime_hours`): it goes off when they end (`follow_realtime`).
    pub(crate) realtime_until: std::sync::atomic::AtomicI64,
    pub(crate) realtime_hours: Mutex<String>,
    /// Addresses are being placed on the map.
    pub(crate) locating: AtomicBool,
    /// The maps' relay on the loopback (sioul-sync's `tiles`), once started (`map::start_relay`).
    pub(crate) tiles: std::sync::OnceLock<sioul_sync::tiles::Relay>,
    /// Bitwarden's session, once unlocked; in memory only.
    pub(crate) bitwarden: Mutex<Option<crate::sites::Vault>>,
    /// A forecast is being fetched.
    pub(crate) weather_fetching: AtomicBool,
    /// Accounts whose older mail waits for room on the disk, already said.
    pub(crate) held_back: Mutex<std::collections::BTreeSet<String>>,
    /// Cancel on Google's or Microsoft's sign-in: its wait for the browser ends.
    pub(crate) oauth_stop: AtomicBool,
    /// Microsoft's sign-in waiting for your Yes or No (`answer_microsoft`).
    pub(crate) microsoft_answer: Mutex<Option<std::sync::mpsc::Sender<bool>>>,
    /// When you were last at this window (Unix seconds): reminders follow you.
    pub(crate) active: std::sync::atomic::AtomicI64,
    /// When the plan was last made again on the clock (Unix seconds), and for which day.
    pub(crate) planned_at: std::sync::atomic::AtomicI64,
    pub(crate) planned_day: std::sync::atomic::AtomicI64,
    /// What the full views' heads show, held for the window (viewdisplays.rs).
    pub(crate) view_displays: crate::viewdisplays::Displays,
    /// One computation at a time for each set of pages (`coalesced`); the
    /// minute asks whether the views' runs (`nowkept::made`).
    pub(crate) views_job: Job,
    pub(crate) mail_job: Job,
    pub(crate) pim_job: Job,
    pub(crate) work_job: Job,
    /// What the Tasks job was asked (`work::work_run`): the plan made again, today laid again.
    pub(crate) work_replan: AtomicBool,
    pub(crate) work_relay: AtomicBool,
    /// A re-plan asked and not published yet (`work::show_work` until its
    /// publish): the agenda keeps the days it shows rather than draw today
    /// from the older plan beside the newer calendars (review of 3a2fbd4, later 4).
    pub(crate) replan_due: AtomicBool,
    pub(crate) health_job: Job,
    /// What now is for, made off the window's thread and kept for it
    /// (`nowkept`): the status line's JSON and the mode on this device; and
    /// the job that makes it, one run for every ask meanwhile.
    pub(crate) now_kept: crate::nowkept::Keeper,
    pub(crate) now_job: Job,
    /// What the hours keep between two asks (`hours::Hours`: Health's
    /// blocks, today's events, the slots of time for you), handed to every
    /// reader of the hours this window's threads run.
    pub(crate) hours: crate::hours::Hours,
    /// The Time page (`projects::show_time`), and what it asked last: period, day, project.
    pub(crate) time_job: Job,
    pub(crate) time_asked: Mutex<(String, String, String)>,
    /// The Projects page (`projects::show_page`), and the project it asked open last.
    pub(crate) projects_job: Job,
    pub(crate) projects_asked: Mutex<String>,
    /// The agenda filter's turns pressed (`agenda::turn_later`), in their order,
    /// written by a writer's thread (`agenda_turn_job`), never on the window's:
    /// the page shows each at once from what it holds (15 December 2026).
    pub(crate) agenda_turns: Mutex<Vec<crate::agenda::Turned>>,
    pub(crate) agenda_turn_job: Job,
    /// The agenda's days (`agenda::show_agenda`), and only the newest shown.
    pub(crate) agenda_job: Job,
    pub(crate) agenda_generation: AtomicU64,
    pub(crate) agenda_shown_generation: AtomicU64,
    /// The runs that made days, counted apart: a newer run that made only the
    /// overlaps never drops them (review of 85da7f0, later 10).
    pub(crate) agenda_days_generation: AtomicU64,
    pub(crate) agenda_days_shown_generation: AtomicU64,
    /// The agenda page asked for its days once: from then on the job follows the plan and the calendars.
    pub(crate) agenda_asked: AtomicBool,
    /// The days shown once already, made from the first plan before the page asked (`agenda::days_wanted`).
    pub(crate) agenda_prefilled: AtomicBool,
    /// The first page's views as they came, from the last view kept or fresh, for their timing lines (`perf`).
    pub(crate) start: crate::perf::Start,
    /// The views the window shows now, kept for the next start (`lastview::fresh`), and whether their write is asked.
    pub(crate) last_view: Mutex<crate::lastview::LastView>,
    pub(crate) last_view_writing: AtomicBool,
    /// The read of the last view this device showed, begun as the window's
    /// object was made (`WindowShared`, `lastview::read_early`): its
    /// receiving end, taken once by `start` (`lastview::show_at_start`).
    pub(crate) last_view_early: Mutex<Option<std::sync::mpsc::Receiver<Option<crate::lastview::Shown>>>>,
    /// The start's views' jobs started (`start_jobs`): at `start`, or with the first frame.
    pub(crate) jobs_started: AtomicBool,
    /// The sequences' conversion running (`work::convert_sequences`, review 24
    /// R24-1): one run at a time, never two reading the same sequences.
    pub(crate) sequences_converting: AtomicBool,
    /// The Porch's triages kept for the next start (`porchcopy`): read back
    /// once, a making since the last write, and the write waiting `porchcopy::GATHER`.
    pub(crate) triages_restored: AtomicBool,
    pub(crate) triages_dirty: AtomicBool,
    pub(crate) triages_saving: Arc<AtomicBool>,
    /// Mail reports' changes waiting `REPORTS_GATHER` to make the views once (`settled`).
    pub(crate) reports_settling: Arc<AtomicBool>,
}

/// The window's `Shared` (`SioulRust`), made as QML makes the window's
/// `Sioul` (main.qml): before any page, and before `start`. What the window
/// kept between sessions is read into it then, so that a page that reads it
/// at once, as a property's first value, reads it as it was left: the task
/// and notes pages' choices and how each page was left (`work::WorkState`, a
/// Porch card answered "Leave as is", a section folded). Read only: nothing
/// is written or migrated here.
struct WindowShared(Arc<Shared>);

impl Default for WindowShared {
    fn default() -> WindowShared {
        // The last view this device showed, read from here on while QML makes the rest of the
        // window (main.qml declares `Sioul` first), handed to `start` through this object alone.
        let last_view_early = Mutex::new(Some(crate::lastview::read_early()));
        WindowShared(Arc::new(Shared { work: Mutex::new(work::WorkState::load()), last_view_early, issues: crate::issues::begin("window"), ..Shared::default() }))
    }
}

impl Drop for WindowShared {
    /// The window's object gone, at Sioul's end: what was filed in the last seconds is written.
    fn drop(&mut self) {
        self.0.issues.close();
        sioul_core::connections::settle();
    }
}

/// The plan is made again every twelve hours, and when the day changes: a task
/// not done by its planned day moves on, and what waits for it follows.
const REPLAN_EVERY: i64 = 12 * 3600;

/// How long what you did stays in the status line before routine news.
const SAID_FOR: std::time::Duration = std::time::Duration::from_secs(30);

/// Whether Sioul may reach your files by their path ("All files access" on
/// Android; always elsewhere): the window's question, and the plain files'
/// (`plainsync`), from any thread.
pub(crate) fn all_files_access() -> bool {
    #[cfg(target_os = "android")]
    {
        // SAFETY: android/main.cpp's, asking Android through Java (a thread of Sioul's is attached there).
        unsafe { sioul_android_files_access() }
    }
    #[cfg(not(target_os = "android"))]
    true
}

pub(crate) fn config_path() -> PathBuf {
    #[cfg(test)]
    if let Some(own) = TEST_CONFIG.with(|own| own.borrow().clone()) {
        return own;
    }
    config::default_path()
}

#[cfg(test)]
thread_local! {
    /// A test's own configuration, on its thread alone (`config_path`): what
    /// it writes there leaves the stand-in configuration the other tests of
    /// the process share as it was.
    pub(crate) static TEST_CONFIG: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn load_config() -> Config {
    config_parsed().0
}

/// The settings, only when their file is there and reads: what takes
/// something away on their word (a subscribed calendar's copy, a series'
/// pauses) asks this, never the defaults a file that does not read gives
/// (the calendars' review, F19, F27).
pub(crate) fn config_read() -> Option<Config> {
    let (config, reads) = config_parsed();
    reads.then_some(config)
}

/// The settings as `load_config` gives them, and whether their file is
/// there and reads.
fn config_parsed() -> (Config, bool) {
    // Read a hundred times a minute: parsed again only when the file changed
    // (its size or its time), as the sharing or another window may change it.
    // A time younger than two seconds is not trusted: two writings of one size
    // within a tick of the clock look alike.
    // By file (one, but in tests); `None`: the file read under that stamp but
    // its text did not parse.
    type Parsed = (u64, std::time::SystemTime, Option<Config>);
    static PARSED: Mutex<BTreeMap<PathBuf, Parsed>> = Mutex::new(BTreeMap::new());
    // The settings as their file said when it last read, by file (one, but in tests).
    static LAST_READ: Mutex<BTreeMap<PathBuf, Config>> = Mutex::new(BTreeMap::new());
    let path = config_path();
    // Meanwhile what the file said when it last read is given, else the
    // defaults, said not to read (`config_read`): nothing is taken away on
    // that word.
    let unread = |path: &PathBuf| {
        let mut config = LAST_READ.lock().ok().and_then(|last| last.get(path).cloned()).unwrap_or_default();
        config.storage = sioul_core::storage::Storage::here();
        (config, false)
    };
    let settled = |time: &std::time::SystemTime| time.elapsed().is_ok_and(|age| age > std::time::Duration::from_secs(2));
    let stamp = crate::files::metadata(&path).ok().and_then(|m| Some((m.len(), m.modified().ok()?))).filter(|(_, time)| settled(time));
    if let Some((size, time)) = stamp
        && let Ok(parsed) = PARSED.lock()
        && let Some((s, t, config)) = parsed.get(&path)
        && *s == size
        && *t == time
    {
        let Some(config) = config else { return unread(&path) };
        // Where this device keeps its lists, read each time: the move's switch
        // writes the state folder alone, never the file whose stamp is kept here.
        let mut config = config.clone();
        config.storage = sioul_core::storage::Storage::here();
        return (config, true);
    }
    // A file there that could not be read this time (on Windows, a copy an
    // antivirus held at that moment, Sioul's own start the likeliest; a lock
    // refused on the window's thread) is not a profile without settings, and
    // is never cached: it is read again at the next ask. Its defaults, cached
    // under the file's stamp, made the Accounts page say "No account yet"
    // while three accounts synced, until the file changed (issue #6, 8
    // December 2026; review of windows-2, W2: the first read of a start too).
    let Ok(text) = crate::files::read_to_string(&path) else {
        return unread(&path);
    };
    // A text that read but does not parse (a hand edit with a mistake, a file
    // from a newer device) stays so while its stamp does: remembered under
    // the stamp, never parsed again at each ask (one antivirus scan each on
    // Windows); what it last said is given meanwhile, never kept as its
    // own (review of 0.3.0, W3).
    let config = match Config::from_text(&path, &text) {
        Ok(config) => config,
        Err(_) => {
            if let (Some((size, time)), Ok(mut parsed)) = (stamp, PARSED.lock()) {
                parsed.insert(path.clone(), (size, time, None));
            }
            return unread(&path);
        }
    };
    // The words this program looks for, said once each time the file is read (`words::current`).
    // Never by a test's own configuration (`TEST_CONFIG`, its thread's alone): said for the
    // whole process, its words changed the stamp every mail index of the other tests is read
    // by, and an index read as stale gave no message (`mail::tests::proven_mail_is_brought_back_as_the_row_says`).
    #[cfg(test)]
    let process_s_own = TEST_CONFIG.with(|own| own.borrow().is_none());
    #[cfg(not(test))]
    let process_s_own = true;
    if process_s_own {
        sioul_core::words::set_current(sioul_core::words::Words::of(&config));
    }
    if let Ok(mut last) = LAST_READ.lock() {
        last.insert(path.clone(), config.clone());
    }
    if let (Some((size, time)), Ok(mut parsed)) = (stamp, PARSED.lock()) {
        parsed.insert(path, (size, time, Some(config.clone())));
    }
    (config, true)
}

/// A save of Sioul's own state (`filelock::save_state_merged`) said: its
/// refusal; else, once, that a file of it which no longer read was moved
/// aside, then `done` (nothing when empty).
pub(crate) fn state_saved(path: &std::path::Path, saved: Result<Option<std::path::PathBuf>, String>, done: String) -> String {
    match saved {
        Err(e) => e,
        Ok(None) => done,
        Ok(Some(copy)) => {
            let moved = sioul_core::filelock::broken_set_aside(tr(), path, &copy);
            if done.is_empty() { moved } else { format!("{moved} {done}") }
        }
    }
}

/// One translator for the session: the configuration's language, else the session's.
pub(crate) fn tr() -> &'static Translator {
    static TRANSLATOR: OnceLock<Translator> = OnceLock::new();
    let tr = TRANSLATOR.get_or_init(|| Translator::new(&load_config().language.unwrap_or_else(session_language)));
    // What this device is, named in its sentences ("this tablet"), said once per
    // process, the background service's too (devicekind.rs).
    crate::devicekind::name_in_words_once();
    tr
}

/// The session's language: its variables (LC_ALL, LC_MESSAGES, LANG) when it
/// has them, as on Linux; else the system's own setting, as Qt reads it on
/// Windows and macOS, where a window started from the desktop gets none.
fn session_language() -> String {
    let said = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().any(|v| std::env::var(v).is_ok_and(|l| !l.trim().is_empty()));
    if said {
        return i18n::system_language();
    }
    system_locale().unwrap_or_else(i18n::system_language)
}

/// Windows' language for the user ("fr-FR"), as `QLocale::system()` reads it.
#[cfg(windows)]
fn system_locale() -> Option<String> {
    #[link(name = "kernel32")]
    // SAFETY: kernel32's own, as winnls.h declares it: a buffer of UTF-16 and its size in characters, the length written back.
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

pub(crate) fn say(id: &str, pairs: &[(&str, String)]) -> String {
    let mut args = i18n::args();
    for (key, value) in pairs {
        // A whole number goes as a number, so that "one" and "other" choose by
        // it ("1 message", "2 messages"); one written otherwise ("007") stays as written.
        match value.parse::<i32>() {
            Ok(n) if n.to_string() == *value => args.set(key.to_string(), n),
            _ => args.set(key.to_string(), value.clone()),
        }
    }
    tr().text(id, Some(&args))
}

fn made_id(answer: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(answer).ok()?.get("id")?.as_str().filter(|id| !id.is_empty()).map(str::to_string)
}

pub(crate) fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// A file's address for Qt and the desktop: "file:///home/me/A%20b.pdf", and
/// "file:///C:/Users/me/A%20b.pdf" on Windows; what an address cannot hold as
/// is ("#", "?", spaces, accents) percent-encoded, so the file itself is reached.
pub(crate) fn file_url(path: &Path) -> String {
    fn encoded(path: &str) -> String {
        path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-._~!$&'()*+,;=:@".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
    }
    let text = path.to_string_lossy().into_owned();
    #[cfg(windows)]
    let text = windows_slashed(&text);
    match text.strip_prefix("//") {
        // "//server/share/…": a network share, its server named (Windows).
        Some(share) if cfg!(windows) => format!("file://{}", encoded(share)),
        _ => format!("file://{}", encoded(&text)),
    }
}

/// A Windows path as an address writes it: "C:\a" → "/C:/a", "\\server\s" →
/// "//server/s", without the "\\?\" `canonicalize` puts in front.
#[cfg(any(windows, test))]
fn windows_slashed(text: &str) -> String {
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(text).to_string(),
    };
    let slashed = plain.replace('\\', "/");
    if slashed.starts_with("//") { slashed } else { format!("/{slashed}") }
}

/// Back from an address to a Windows path: "/C:/a" → "C:\a", "server/s" → "\\server\s".
#[cfg(any(windows, test))]
fn windows_path(decoded: &str) -> String {
    let bytes = decoded.as_bytes();
    let path = if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        decoded[1..].to_string()
    } else if decoded.starts_with('/') {
        decoded.to_string()
    } else {
        format!("//{decoded}")
    };
    path.replace('/', "\\")
}

/// The file a `file://` address names (a drop, a folder), its
/// percent-escapes undone; "file:///C:/…" is "C:\…" on Windows. Anything
/// else is a path already. A file dialog's answer goes through `chosen`
/// instead: a phone's is a `content://` address, which only Android reads.
pub(crate) fn local_path(url: &str) -> PathBuf {
    let Some(rest) = url.strip_prefix("file://") else { return PathBuf::from(url) };
    // "file://localhost/…" is this computer too.
    let rest = rest.strip_prefix("localhost/").map_or_else(|| rest.to_string(), |r| format!("/{r}"));
    let decoded = crate::projects::percent_decoded(&rest);
    #[cfg(windows)]
    let decoded = windows_path(&decoded);
    PathBuf::from(decoded)
}

/// The lock of something done one at a time, when nothing holds it; a panic
/// in an earlier run (bad data in a file) does not stop it for the session.
pub(crate) fn one_at_a_time(lock: &Mutex<()>) -> Option<std::sync::MutexGuard<'_, ()>> {
    match lock.try_lock() {
        Ok(guard) => Some(guard),
        Err(std::sync::TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// A page computed on a thread, one computation at a time: asked again while
/// one runs, it runs once more after it, with everything changed meanwhile.
/// Fetches and changes ask often; a thread each would pile up on a slow disk.
#[derive(Default)]
pub(crate) struct Job {
    running: AtomicBool,
    again: AtomicBool,
    /// Asked while Sioul was put away: done once it is back.
    deferred: AtomicBool,
    /// Who asked since its last run, in the first minute: said with each run (`perf::job_line`).
    asked_by: crate::perf::Askers,
}

impl Job {
    /// Whether its work runs now: what it writes meanwhile, it shows itself (`changes::settle` waits for it).
    pub(crate) fn busy(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

/// Sioul put away on a phone: the pages are not computed for nobody (Android
/// stops an app that works in the background); each job asked meanwhile runs
/// once when it is back (`back_here`).
pub(crate) static AWAY: AtomicBool = AtomicBool::new(false);

/// A computer's window hidden in the tray, no other window of Sioul's open
/// (main.qml's `viewsHeld`): the Porch, the budgets and the accounts, which
/// only that window shows, are not made for nobody (`show`); asked meanwhile,
/// made once when it shows again (`set_hidden`). Mail's reports, the minute's
/// changes and the sharing's go on as before.
pub(crate) static HIDDEN: AtomicBool = AtomicBool::new(false);

/// Your accounts as the Accounts page lists them (`accounts`), from the
/// configuration and the last syncs' lines alone: readable from any thread,
/// and quick, so that the page never waits for the Porch to list them (issue
/// #6: "No account yet" while the whole mail was read for the Porch).
pub(crate) fn accounts_view(shared: &Shared) -> String {
    let statuses = shared.statuses.lock().map(|s| s.clone()).unwrap_or_default();
    let config = load_config();
    let wanted = passwords_wanted(shared, &config);
    json(&with_waiting(&config, view::accounts(&config, tr(), &statuses, &wanted)))
}

/// Each password account's `waiting`: what its password would go to that it
/// was not given for on this device (`sioul_sync::bound::pending`), named on
/// its sign-in dialog.
fn with_waiting(config: &Config, mut views: Vec<view::AccountView>) -> Vec<view::AccountView> {
    for shown in views.iter_mut().filter(|v| v.password_based) {
        if let Some(account) = config.every_account().find(|a| a.id == shown.id) {
            shown.waiting = sioul_sync::bound::pending(account).unwrap_or_default().join(", ");
        }
    }
    views
}

/// The agendas' setup (`agendas_setup`): readable from any thread.
pub(crate) fn agendas_setup_view(shared: &Shared) -> String {
    // What each account's last sync said went wrong, the whole account or some of its
    // calendars: the "Synced" of those agendas alone says so, with why.
    let said = shared.dav_said.lock().map(|s| s.clone()).unwrap_or_default();
    let contacts = work::loaded_known(shared).unwrap_or_default();
    crate::agenda::setup(&said, &crate::mail::hidden_later(shared), &contacts.contacts)
}

/// A view's settings, as JSON (`settings`): readable from any thread, so that
/// a page that waits on slow reads (every task list, the keyring) asks it off
/// the window's thread (`projects::show_page`, `ask("settings-<view>")`). Every
/// view's helpers touch no Qt object: they read the configuration, the keyring,
/// statics kept by the window (`colour::said`, `letters::reader_hint`), and on
/// Android the screen's width through Java (`steps::java`, callable from any thread).
pub(crate) fn settings_rows(shared: &Arc<Shared>, view: &str) -> String {
    let config = load_config();
    let lists: Vec<(String, String)> = sioul_core::tasks::lists().into_iter().filter(|c| !c.read_only).map(|c| (format!("{}/{}", c.account, c.id), c.label(&config, tr()))).collect();
    let store = config.places().and_then(|places| ProjectStore::open(&places).ok());
    // What belongs to an optional feature that is off is left out (docs/features.md); the keys alone are read.
    let mut rows = sioul_core::settings::for_view_with(view, &config, tr(), &lists, store.as_ref(), &sioul_core::features::Features::read(&config));
    // The categories are the tasks': the core does not read them.
    if view == "tasks" {
        let categories = work::categories_in_use(shared);
        if !categories.is_empty() {
            let at = rows.iter().position(|r| r.key == "tasks.kind").map_or(rows.len(), |i| i + 1);
            rows.insert(at, sioul_core::settings::categories(tr(), categories));
        }
    }
    // Whether the keyring keeps a key: the core does not read the keyring.
    for row in rows.iter_mut().filter(|r| r.key == "ai_key") {
        // The keyring not answering: shown as kept, never as none (nothing is forgotten).
        row.value = config::SettingValue::Bool(!matches!(sioul_sync::shield_ai::api_key(), Ok(None)));
    }
    // Whether the session starts the reminders' watcher: the desktop's own entry says.
    for row in rows.iter_mut().filter(|r| r.key == "reminders_closed") {
        row.value = config::SettingValue::Bool(crate::remind::background());
    }
    // On a phone, whether Android lets the events' reminders come on time.
    if cfg!(target_os = "android") {
        for row in rows.iter_mut().filter(|r| r.key == "reminders.before_event") {
            row.line = tr().text(if crate::alarms::exact() { "set-reminders-before-exact" } else { "set-reminders-before-inexact" }, None);
        }
    }
    for row in rows.iter_mut().filter(|r| r.key == "passwords_shown") {
        row.value = config::SettingValue::Bool(work::view_flag(shared, "passwords-shown"));
    }
    // Where scans arrive: what installs the reading programs, when this computer lacks them.
    for row in rows.iter_mut().filter(|r| r.key == "letters.inbox") {
        let hint = crate::letters::reader_hint();
        if !hint.is_empty() {
            row.line = say("letters-reader-missing", &[("hint", hint)]);
        }
    }
    // What this device is found to be, named in its first choice: Android's width is read here.
    for row in rows.iter_mut().filter(|r| r.key == "device_kind") {
        if let Some(first) = row.choices.first_mut() {
            first.label = sioul_core::settings::device_kind_found(tr(), crate::devicekind::guessed());
        }
    }
    // colour: what this screen gets, said under its switch (the Sites page's ⚙);
    // neither line on a phone, whose sites open in the browser (docs/colour.md).
    if cfg!(target_os = "android") {
        rows.retain(|r| r.key != "screen_colours" && r.key != "calmer_colours");
    }
    #[cfg(not(target_os = "android"))]
    for row in rows.iter_mut().filter(|r| r.key == "screen_colours") {
        use crate::colour::Said;
        let said = match crate::colour::said() {
            Said::Converted(name) if !name.is_empty() => say("colour-said-converted", &[("profile", name)]),
            Said::Converted(_) => tr().text("colour-said-converted-unnamed", None),
            Said::Desktop => tr().text("colour-said-desktop", None),
            Said::Plain => tr().text("colour-said-plain", None),
            Said::Off | Said::Unknown => String::new(),
        };
        if !said.is_empty() {
            row.line = said;
        }
    }
    // The phone's home screen card: its details, this device's own (homecard.rs).
    if crate::homecard::has_setting()
        && let Some(at) = rows.iter().position(|r| r.key == "passwords_shown")
    {
        let row = crate::homecard::setting(&rows[at].group, &rows[at].section, !work::view_flag(shared, crate::homecard::PLAIN));
        rows.insert(at + 1, row);
    }
    json(&rows)
}

/// Runs `work` on a thread for the job `which` picks out (see `Job`). Each
/// run is said in the first minute (`perf::job_line`: `name`, how long, on
/// which thread, and who asked since the last run, by the place of the
/// first function up the calls that is not `#[track_caller]`).
#[track_caller]
pub(crate) fn coalesced(shared: &Arc<Shared>, name: &'static str, which: fn(&Shared) -> &Job, work: impl Fn(&Arc<Shared>) + Send + 'static) {
    let job = which(shared);
    job.asked_by.asked(std::panic::Location::caller(), crate::since_start());
    if AWAY.load(Ordering::SeqCst) {
        job.deferred.store(true, Ordering::SeqCst);
        return;
    }
    job.again.store(true, Ordering::SeqCst);
    if job.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let shared = Arc::clone(shared);
    crate::spawn_named("backend", move || {
        let job = which(&shared);
        loop {
            while job.again.swap(false, Ordering::SeqCst) {
                let asks = job.asked_by.take();
                let began = std::time::Instant::now();
                // A panic on bad data leaves the next computations free to run.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&shared)));
                crate::perf::job_ran(name, began.elapsed(), &asks);
            }
            job.running.store(false, Ordering::SeqCst);
            // Asked between the two lines above: once more, unless another thread took it.
            if !job.again.load(Ordering::SeqCst) || job.running.swap(true, Ordering::SeqCst) {
                break;
            }
        }
    });
}

/// The notes folder's state (`notesFolder`), found off the window's thread (a
/// drive that does not answer never holds the window), then set when it
/// changed; once it was known, a change shows again what reads the folder.
pub(crate) fn notes_folder_now(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), shared.clone());
    crate::spawn_named("backend", move || {
        let found = serde_json::to_string(&load_config().notes_folder()).unwrap_or_default();
        let qt_again = qt.clone();
        let _ = qt.queue(move |mut sioul| {
            let before = sioul.notes_folder().to_string();
            if before == found {
                return;
            }
            sioul.as_mut().set_notes_folder(QString::from(&found));
            if !before.is_empty() {
                show(&qt_again, &shared);
                work::show_work(&qt_again, &shared);
            }
        });
    });
}

/// Where Sioul's lists are and the move stands (`storageMove`), found off the
/// window's thread (it reads the sharing folder's entries and lists the notes
/// folder), then set when it changed.
pub(crate) fn storage_move_now(hours: &crate::hours::Hours, qt: &QtThread) {
    let qt = qt.clone();
    let hours_kept = hours.clone();
    crate::spawn_named("backend", move || {
        let found = crate::storage::view_json(&hours_kept);
        let _ = qt.queue(move |mut sioul| {
            if sioul.storage_move().to_string() != found {
                sioul.as_mut().set_storage_move(QString::from(&found));
            }
        });
    });
}

/// How long text reads, for the window's theme; and whether the places show their names.
/// Tags' looks for the window (`tag_looks`): {type: {key: {icon, colour,
/// coloured}}}, a preset topic's suggested icon included (`looks::looks`).
pub(crate) fn tag_looks_json() -> String {
    let config = load_config();
    let mut all = serde_json::Map::new();
    for kind in sioul_core::looks::KINDS {
        let mut set = serde_json::Map::new();
        for (key, look) in sioul_core::looks::looks(&config, kind) {
            let coloured = look.icon.as_deref().and_then(sioul_core::looks::icon_entry).is_some_and(|i| i.coloured);
            set.insert(key, serde_json::json!({ "icon": look.icon.unwrap_or_default(), "colour": look.colour.unwrap_or_default(), "coloured": coloured }));
        }
        all.insert(kind.to_string(), serde_json::Value::Object(set));
    }
    serde_json::Value::Object(all).to_string()
}

/// One change of a setting written, on the settings' writer's thread
/// (`settingswriter`): its value through its own door (`settings::change`, or
/// the keyring, a folder's move, a category's rename…), then what it changes
/// shown again; the window told either way (`setting_written`, its key and
/// what went wrong, "" when written), a refusal said on the status line too.
/// What writes a setting's change on the settings' writer's thread.
/// The settings writer's key for an availability saved from Agenda ⚙ (`save_availability`):
/// never merged, each save carries its own fields and token.
pub(crate) const AVAILABILITY_SAVE: &str = crate::settingswriter::AVAILABILITY_SAVE;
/// The settings writer's key for a model of task saved from the rule editor (`save_rule_model`):
/// never merged, each save carries its own fields and token.
pub(crate) const RULE_MODEL_SAVE: &str = crate::settingswriter::RULE_MODEL_SAVE;

fn setting_work(qt: &QtThread, shared: &Arc<Shared>) -> crate::settingswriter::Work {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    Arc::new(move |order: crate::settingswriter::Order| {
        // A write that panics is said, as a refusal is, and the writer goes on (review 10 R10-2).
        let key = order.key.clone();
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write_setting(&qt, &shared, order))).is_err() {
            let problem = tr().text("task-save-failed-unknown", None);
            tell(&qt, &shared, problem.clone());
            let _ = qt.queue(move |mut sioul| sioul.as_mut().setting_written(QString::from(&key), QString::from(&problem)));
        }
    })
}

/// Where the settings still waiting when Sioul ends, or is put away on a
/// phone, are kept for the next start (`settingswriter::keep_waiting`).
fn settings_kept_path() -> PathBuf {
    config::state_dir().join("settings-waiting.json")
}

/// The settings' writer given `limit` to write what waits; what still waits
/// then is kept on disk for the next start (review 10 R10-5). Off the window's
/// thread but at closing.
fn settle_settings(shared: &Shared, limit: std::time::Duration) {
    if !shared.settings_writer.flush(limit) {
        let kept = shared.settings_writer.keep_waiting(&settings_kept_path(), &config_path());
        eprintln!("sioul: {kept} setting(s) still being written: kept for the next start");
    }
}

/// The status line for the settings kept at the last closing and not written at this start,
/// by their names in Settings (their keys when no page shows them).
/// A setting only this device writes, whatever the sharing (review 13 R13-5): the sharing's
/// local settings, a reminder closed, a held message's decision.
fn kept_locally(key: &str) -> bool {
    sioul_sync::share::is_local_setting(key) || key == "reminders_closed" || key.starts_with("plain.held.")
}

/// What the start says of what the last run left undone, in one line (review 13 R13-2): the
/// settings not written, the drafts whose last words were not saved, then each kind of act
/// left waiting (a Send first), each draft named once by `subject`. "" when nothing.
fn kept_line(settings: Option<String>, changed: &[crate::draftswriter::KeptSave], unfinished: &[crate::draftswriter::KeptSave], subject: impl Fn(&str) -> String) -> String {
    let named = |ids: Vec<&str>| -> String {
        let mut names: Vec<String> = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for id in ids {
            if !seen.contains(&id) {
                seen.push(id);
                names.push(subject(id));
            }
        }
        names.join(", ")
    };
    let mut parts: Vec<String> = settings.into_iter().collect();
    if !changed.is_empty() {
        parts.push(say("compose-kept-dropped", &[("drafts", named(changed.iter().map(|k| k.id.as_str()).collect()))]));
    }
    for what in ["send", "discard", "detach", "attach"] {
        let ids: Vec<&str> = unfinished.iter().filter(|k| k.what == what).map(|k| k.id.as_str()).collect();
        if !ids.is_empty() {
            parts.push(say(&format!("compose-kept-{what}"), &[("drafts", named(ids))]));
        }
    }
    parts.join(" ")
}

/// A draft named for the start's line: its subject, or "(no subject)"; read off the window's thread.
fn draft_subject(id: &str) -> String {
    let subject = sioul_core::compose::Draft::by_id(id).map(|d| d.subject).unwrap_or_default();
    if subject.trim().is_empty() {
        tr().text("mail-no-subject", None)
    } else {
        say("compose-kept-draft", &[("subject", subject)])
    }
}

fn settings_dropped_line(dropped: &[crate::settingswriter::Order]) -> String {
    let config = load_config();
    let named: Vec<sioul_core::settings::Setting> = std::iter::once("parameters").chain(sioul_core::settings::PAGES.iter().copied()).flat_map(|view| sioul_core::settings::for_view(view, &config, tr(), &[], None)).collect();
    let mut names: Vec<String> = Vec::new();
    for order in dropped {
        let name = named.iter().find(|s| s.key == order.key).map_or_else(|| order.key.clone(), |s| s.label.clone());
        if !names.contains(&name) {
            names.push(name);
        }
    }
    say("settings-kept-dropped", &[("count", names.len().to_string()), ("names", names.join(", "))])
}

fn write_setting(qt: &QtThread, shared: &Arc<Shared>, order: crate::settingswriter::Order) {
    let (key, access) = (order.key.clone(), order.access);
    let result = match (key.as_str(), order.value.clone()) {
        ("notes_documents", config::SettingValue::Bool(on)) => crate::storage::notes_in_documents(on, access),
        ("notes_documents.declined", config::SettingValue::Bool(_)) => crate::storage::notes_documents_declined(),
        // The AI's key goes to the keyring, never to the configuration; an empty one is forgotten.
        ("ai_key", config::SettingValue::Text(secret)) => sioul_sync::shield_ai::save_api_key(&secret).map_err(|e| e.sentence(tr(), "Anthropic")),
        // GitHub's issues now come through its extension: Enable, the move (`extensions::move_github`).
        ("github.move", config::SettingValue::Bool(true)) => {
            crate::extensions::move_github(qt);
            Ok(())
        }
        // The map's search service: "", "none" or an https address, refused in the window's words.
        (sioul_core::mapsearch::KEY, config::SettingValue::Text(address)) => sioul_core::mapsearch::checked(&address, tr()).and_then(|address| sioul_core::settings::change(&config_path(), &order.key, order.shown.as_ref(), &config::SettingValue::Text(address))),
        ("task_categories", config::SettingValue::Rename(change)) => work::rename_category(qt, shared, &change.from, &change.to),
        ("reminders_closed", config::SettingValue::Bool(on)) => crate::remind::set_background(on),
        // An availability's card or « Nouvelle disponibilité… » (Agenda ⚙): its answer, with the
        // window's token, told as the servers' answers are; a refusal said there, on the card,
        // once (not in the status line too).
        (AVAILABILITY_SAVE, config::SettingValue::Text(text)) => {
            // Under catch_unwind: a save that breaks still answers the card (review 18 R18-8).
            let answer: serde_json::Value = serde_json::from_str(&crate::servers::save_availability_answered(&text)).unwrap_or_default();
            let told = json(&serde_json::json!({ "token": order.raw, "id": answer["id"].as_str().unwrap_or_default(), "problem": answer["problem"].as_str().unwrap_or_default() }));
            let _ = qt.queue(move |mut sioul| sioul.as_mut().agenda_shared(QString::from("availability-saved"), QString::from(&told)));
            Ok(())
        }
        // A model of task from the rule editor's fold: saved over the stored one, answered with the
        // window's token and the editor's choices read again here; a refusal said in the editor alone.
        (RULE_MODEL_SAVE, config::SettingValue::Text(text)) => {
            let answer: serde_json::Value = serde_json::from_str(&crate::wiring::save_model(&text)).unwrap_or_default();
            let choices: serde_json::Value = serde_json::from_str(&crate::wiring::choices(shared)).unwrap_or_default();
            let told = json(&serde_json::json!({ "id": answer["id"].as_str().unwrap_or_default(), "error": answer["error"].as_str().unwrap_or_default(), "choices": choices }));
            let token = order.raw.clone();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().rule_model_saved(QString::from(&token), QString::from(&told)));
            Ok(())
        }
        // Your own health (Settings ▸ AI agents): into the persons' store, here on the writer's thread
        // with whether the sharing can bring a lost list back, read from state files alone (review F1, F2).
        (sioul_core::agents::OWN_HEALTH_KEY, config::SettingValue::Bool(open)) => sioul_core::persons::set_own_health_by_hand(&sioul_core::persons::Persons::default_path(), open, crate::share::persons_rebuildable()).map(|_| ()),
        // The papers' or letters' folder (Papers ▸ ⚙, Letters ▸ ⚙): once Sioul's lists moved, the files follow, off this thread.
        // The person's word on a hold of the plain files (Settings ▸ Sharing): done at the next step, at once.
        (k, _) if k.starts_with("plain.held.") => crate::plainsync::decide(qt, shared, k),
        ("papers.folder" | "letters.folder", config::SettingValue::Text(folder)) => crate::storage::change_folder(qt, shared, &order.key, &folder),
        // The notes folder: once the lists moved, never in or around their folders (`storage::check_notes_folder`).
        ("case_store", config::SettingValue::Text(folder)) => crate::storage::check_notes_folder(&folder).and_then(|()| sioul_core::settings::change(&config_path(), &order.key, order.shown.as_ref(), &config::SettingValue::Text(folder))),
        // Where this device reads the extensions' list (Settings ▸ Extensions: « Back to Sioul's list »,
        // « Another list… »): written here, said with Undo, the list read again (`extensions::set_list`).
        (crate::extensions::LIST_KEY, config::SettingValue::Text(typed)) => crate::extensions::set_list(qt, shared, &typed),
        (_, v) =>sioul_core::settings::change(&config_path(), &order.key, order.shown.as_ref(), &v),
    };
    if let Err(problem) = result {
        tell(qt, shared, problem.clone());
        let _ = qt.queue(move |mut sioul| sioul.as_mut().setting_written(QString::from(&key), QString::from(&problem)));
        return;
    }
    // An optional feature switched (Settings ▸ Features, AI agents' general switch, an offer
    // accepted): said once, and what the window hides read again (docs/features.md).
    if let Some(feature) = key.strip_prefix("features.").and_then(sioul_core::features::Feature::parse)
        && let config::SettingValue::Bool(on) = &order.value
    {
        tell(qt, shared, sioul_core::features::said_switched(tr(), &load_config(), feature, *on));
        features_now(qt);
    }
    // What the clients are called names their place in the column.
    if key == "clients.word" {
        features_now(qt);
    }
    // What the setting changes is shown again.
    if let Some(project) = key.strip_prefix("project.").and_then(|k| k.strip_suffix(".routes")) {
        retie_project(qt, shared, project.to_string());
    }
    // A list, a calendar, an address book renamed or deleted: told to the server now.
    if key == "collections"
        && let Some(account) = serde_json::from_str::<serde_json::Value>(&order.raw).ok().and_then(|v| v["from"].as_str().and_then(|f| f.split('/').nth(1)).map(str::to_string))
    {
        pim::nudge(shared, &account);
    }
    // colour: the sites' colours travel with the reading's settings (docs/colour.md).
    if key.starts_with("reading.") || key.starts_with("rows.") || key == "theme" || key == "places_named" || key == "screen_colours" || key == "calmer_colours" || key.starts_with("keys.") {
        // The window's font added here, on the writer's thread, before the window draws in it.
        face_ready();
        let reading = reading_json();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_reading(QString::from(&reading)));
    }
    if key.contains("fetch_minutes") {
        update_paces(shared);
    }
    // The time zone shown: the home card says its times again (the minute's own look then finds no change).
    if key == "agenda.time_zone" {
        let _ = sioul_core::zone::turned();
        crate::homecard::now(&shared.hours);
    }
    // Hours or days off changed: what the time is for now, and what the Porch asks.
    if key.starts_with("window") || key == "time_off" || key == "for_you" {
        crate::nowkept::ask(qt, shared);
    }
    // A time for you changed (docs/areas.md, "Time for you"): the plan lays the day around it again.
    if key == "for_you" {
        work::show_work(qt, shared);
    }
    if key.starts_with("mail.") {
        mail::show_mail(qt, shared);
    }
    // What this device is: the window's, and the others' at the next exchange (its devices' entry).
    // The notes folder moved: whether a sync app carries it, so whether notes and papers travel from here.
    // The notes folder chosen (Notes ⚙, or the Notes page that asked for it): what
    // reads it is shown again.
    if key == "case_store" || key == "notes_documents" {
        crate::devices::parts_now(&shared.hours);
        notes_folder_now(qt, shared);
        show(qt, shared);
        work::show_work(qt, shared);
    }
    // Notes, papers and letters as plain files, or sealed: the sharing's parts as they are now, and a step at once.
    if key.starts_with("plain.") {
        crate::devices::parts_now(&shared.hours);
        crate::plainsync::now_step(qt, shared);
    }
    if key == "device_kind" {
        let _ = qt.queue(|mut sioul| sioul.as_mut().set_device_kind(QString::from(crate::devicekind::kind().word())));
        crate::devicekind::name_in_words();
        crate::devices::form_changed(&shared.hours);
    }
    // "Train here": off stops a training by itself under way here; on, the guard's mark goes (you asked).
    if key == "spam.train_here" {
        crate::spam::train_here_turned(&shared.hours, load_config().spam.trains_here());
    }
    // The air beside the weather, on or off (Settings ▸ Display ▸ Weather).
    if key == "weather.air_quality" {
        weather_air_turned(qt, shared);
    }
    show(qt, shared);
    pim::show_pim(qt, shared);
    work::show_work(qt, shared);
    let _ = qt.queue(move |mut sioul| sioul.as_mut().setting_written(QString::from(&key), QString::default()));
}

/// What the window reads of the optional features (`sioul.features`), with
/// the offer due now (`features::offer_due`), recorded as made the moment it
/// is given (`features::offer`: once per feature, on every device). Reads the
/// files of the features switched off: never on the window's thread.
fn features_json() -> String {
    use sioul_core::features::{self, Feature, Features};
    let config = load_config();
    let mut json = Features::read(&config).json(tr());
    hide_what_has_no_page(&mut json, crate::work::ON_A_PHONE, crate::work::keeps_bookmarks());
    let profile = features::Profile::of(&config);
    let today = sioul_core::zone::now().date();
    let offer: Option<Feature> = features::offer_due(&config, &profile, today).filter(|f| features::offer(&config_path(), *f, today).is_ok());
    // The places under a word of the person's own (PlaceOrder.qml's `said`).
    json["called"] = match config.clients.word.trim() {
        "" => serde_json::json!({}),
        word => serde_json::json!({ "ui-clients": word }),
    };
    json["offer"] = offer.map_or(serde_json::Value::Null, |f| serde_json::json!({ "id": f.id(), "line": say("feature-offer", &[("name", f.name(tr()))]) }));
    // What agents keep reaching on a profile from before 15 December 2026, said once on a computer (AgentsKept.qml).
    json["agents_kept"] = serde_json::json!(!crate::work::ON_A_PHONE && sioul_core::agents::earlier_to_say(&config));
    json.to_string()
}

/// The kinds this device can't make (`work::kinds_without_a_page`) added to the features' hidden
/// kinds, which « Nouveau… » leaves out, and the Bookmarks page to its hidden places on a phone
/// that keeps none (`work::keeps_bookmarks`).
pub(crate) fn hide_what_has_no_page(json: &mut serde_json::Value, phone: bool, bookmarks: bool) {
    if phone
        && !bookmarks
        && let Some(places) = json["hidden"]["places"].as_array_mut()
    {
        places.push(serde_json::json!("ui-bookmarks"));
    }
    if let Some(kinds) = json["hidden"]["kinds"].as_array_mut() {
        kinds.extend(crate::work::kinds_without_a_page(phone, bookmarks).iter().map(|k| serde_json::json!(k)));
    }
}

/// The optional features read again and given to the window, on a thread of
/// their own (`features_json`).
pub(crate) fn features_now(qt: &QtThread) {
    let qt = qt.clone();
    crate::spawn_named("features", move || {
        let json = features_json();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_features(QString::from(&json)));
    });
}

/// The window's font (Settings ▸ Display ▸ « Police »), when it is one Sioul
/// carries, added to the fonts the window may draw in, unless it is there
/// already (`crate::add_face`): off the window's thread (the settings'
/// writer, the configuration's listener), before `reading_json` tells the
/// window its family. At the start, lib.rs `run` adds it before the window.
pub(crate) fn face_ready() {
    let face = load_config().reading.face();
    if face != "system" && !crate::add_face(face, true) {
        eprintln!("Sioul: the font {face} could not be added; the window keeps the system's.");
    }
}

pub(crate) fn reading_json() -> String {
    let config = load_config();
    // The window's keys the person changed (Settings ▸ Keys, Commands.qml).
    let keys = sioul_core::shortcuts::changed(&config);
    let reading = config.reading;
    let emoji = reading.emoji();
    // The whole window's font: its word, and the family the window draws in ("" for the system's).
    let face = reading.face();
    // colour: and the sites' colours, as the Sites page's ⚙ has them (SitesPage.qml, docs/colour.md).
    // The lists' rows (Settings ▸ Display ▸ Rows of the lists, `config::Rows`): every list reads them.
    let rows = &config.rows;
    let rows = serde_json::json!({ "pictures": rows.pictures(), "opacity": rows.opacity(), "colour_coding": rows.colour_coding, "marks": rows.marks, "category_icon": rows.category_icon });
    serde_json::json!({ "family": reading.family, "size": reading.size, "spacing": reading.spacing, "theme": config.theme.unwrap_or_default(), "places_named": config.places_named, "screen_colours": config.screen_colours.unwrap_or(true), "calmer_colours": config.calmer_colours.unwrap_or_default(), "emoji": emoji, "face": face, "face_family": crate::face_family(face), "rows": rows, "keys": keys }).to_string()
}

/// What the Porch and the budgets read: the configuration and its lists.
struct World {
    config: Config,
    store: Option<ProjectStore>,
    known: SenderList,
    /// Who is safe, neutral or blocked.
    senders: porch::Senders,
}

/// One message judged as the Reader judges it, with the settings and who is
/// who: what an agent's ask to leave its list is weighed with
/// (`mail::agent_unsubscribe`); none when it is no message of an account here.
pub(crate) fn judged_for_unsubscribe(file: &Path) -> Option<(Config, porch::Senders, Triaged)> {
    let world = World::load();
    let (_, triaged) = world.judge(&file.to_string_lossy())?;
    Some((world.config, world.senders, triaged))
}

impl World {
    fn load() -> World {
        let config = load_config();
        World {
            // With the mail tied to projects, so their conversations follow.
            store: config.places().and_then(|places| ProjectStore::open(&places).ok()).map(|s| s.with_ties(&sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path())).with_people(&config)),
            known: KnownSenders::load(&config.known_senders_path()),
            senders: porch::Senders::load(&config),
            config,
        }
    }

    /// The mail waiting in the Porch; with `state` empty, all the mail kept.
    fn gather(&self, state: &PorchState) -> Vec<Triaged> {
        self.gather_timed(state).0
    }

    /// `gather`, with what the making met, read and decided (`porch::GatherTimes`).
    fn gather_timed(&self, state: &PorchState) -> (Vec<Triaged>, porch::GatherTimes) {
        let now = sioul_core::zone::now().timestamp().as_second();
        porch::gather_timed(&self.config.mail_sources(), self.store.as_ref(), &self.known, &self.senders, state, now)
    }

    fn ledger(&self) -> Option<Ledger> {
        // With the bank accounts' movements counted in their budgets.
        self.config.records_root().and_then(|root| Ledger::load_with_bank(&root, &sioul_core::words::Words::of(&self.config)).ok())
    }

    fn ledger_path(&self) -> Option<PathBuf> {
        self.config.records_root().map(|root| root.join(budget::LEDGER))
    }

    /// Every message about money, and what becomes of it.
    fn mail_lines(&self, ledger: &Ledger) -> Vec<MailLine> {
        let ignored = MoneyState::load(&MoneyState::default_path()).ignored;
        budget::mail_lines(ledger, &crate::ledger::mail_rules(ledger), &self.gather(&PorchState::default()), &ignored, &sioul_core::words::Words::of(&self.config))
    }

    /// One message file judged as the Porch judges it, only inside the accounts' own mail.
    fn judge(&self, key: &str) -> Option<(PathBuf, Triaged)> {
        let path = crate::files::canonicalize(maildir::locate(Path::new(key))?).ok()?;
        let sources = self.config.mail_sources();
        let inside = sources.iter().any(|s| crate::files::canonicalize(&s.folder).is_ok_and(|f| path.starts_with(f)));
        if !inside {
            return None;
        }
        let now = sioul_core::zone::now().timestamp().as_second();
        let canonical: Vec<_> = sources
            .into_iter()
            .map(|mut s| {
                s.folder = crate::files::canonicalize(&s.folder).unwrap_or(s.folder);
                s
            })
            .collect();
        let triaged = porch::judge(std::slice::from_ref(&path), &canonical, self.store.as_ref(), &self.known, &porch::Senders::default(), now);
        triaged.into_iter().next().map(|t| (path, t))
    }
}

/// Everything the window shows, computed off Qt's thread.
struct Views {
    porch: String,
    budgets: String,
    accounts: String,
    blocked: String,
    shown: BTreeMap<String, ImapOrigin>,
}

/// « Refresh everything » asked outside the window (an agent, the command
/// line; `agentmail::Ask::Refresh`), as its button does it.
pub(crate) fn refresh_everything(qt: &QtThread) {
    if !offline() {
        let _ = qt.queue(|sioul| sioul.sync_now());
    }
}

/// Whether Sioul stays off the network: `SIOUL_DEMO` set, for a demo profile
/// and its pictures. Nothing is fetched or sent by itself; what is kept on
/// this computer is shown.
pub(crate) fn offline() -> bool {
    std::env::var_os("SIOUL_DEMO").is_some()
}

/// The window's step lists that take pictures of the whole window on any profile (`grab_steps`).
const TOUR_LISTS: [&str; 8] = ["tour", "tour-pages", "tour-panels", "tour-settings", "tour-reach", "tour-accounts", "tour-cards", "tour-health"];

/// Where the forecast is kept between fetches (the phone's card reads it too, `homecard`).
pub(crate) fn weather_cache() -> PathBuf {
    sioul_core::weather::cache_in(&config::state_dir())
}

/// Where the air forecast is kept between fetches (the phone's card reads it too).
pub(crate) fn air_cache() -> PathBuf {
    sioul_core::air::cache_in(&config::state_dir())
}

/// A forecast is kept half an hour.
const WEATHER_FRESH: i64 = 30 * 60;

/// The weather applet, from the forecast kept, fetched again when it is half
/// an hour old; nothing without a place. The air quality with it (its
/// pollens and dust in the same request), unless `[weather] air_quality =
/// false`: its forecast kept beside, fetched in the same round as the
/// weather's, never alone (two services, two hosts: one request each). The
/// files and the network on a thread of their own, never the window's.
pub(crate) fn update_weather(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || weather_round(&qt, &shared));
}

/// The air switched on or off in Settings (`weather.air_quality`): off,
/// nothing kept of what is no longer asked for; then the weather and the
/// phone's card as the setting says, off the window's thread.
fn weather_air_turned(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || {
        if !load_config().weather.air() {
            let _ = crate::files::remove_file(air_cache());
        }
        weather_round(&qt, &shared);
        crate::homecard::weather_seen(&shared.hours);
    });
}

/// Where setting `key` lives (`ask("setting-page")`): the page whose ⚙ holds
/// it ("sites"…), or "settings" for Settings, never "" (an answer not made yet).
fn setting_page_of(key: &str) -> String {
    sioul_core::settings::page_of(key, &load_config(), tr()).unwrap_or("settings").to_string()
}

/// The settings the palette finds (`ask("named-settings")`, `settings::index`), those this device has.
fn named_settings() -> String {
    let config = load_config();
    let mut all = sioul_core::settings::index(&config, tr(), &sioul_core::features::Features::read(&config));
    // The sites' colours are a computer's, as `settings_rows` leaves them out of a phone's ⚙.
    if cfg!(target_os = "android") {
        all.retain(|s| s.key != "screen_colours" && s.key != "calmer_colours");
    }
    json(&all)
}

/// Something asked of the drafts, handed to their writer (`draftswriter`): the
/// window's call returns at once.
pub(crate) fn ask_draft(qt: &QtThread, shared: &Arc<Shared>, order: crate::draftswriter::Order) {
    shared.drafts_writer.ask(order, draft_work(qt, shared));
}

/// Where the drafts' saves still waiting when Sioul ends are kept for the next start.
fn drafts_kept_path() -> PathBuf {
    config::state_dir().join("drafts-waiting.json")
}

/// A draft file's stamp, None when it is gone (sent, discarded).
fn draft_stamp(id: &str) -> Option<crate::settingswriter::Stamp> {
    sioul_core::compose::Draft::by_id(id).and_then(|d| crate::settingswriter::stamp_of(&d.path()))
}

/// The drafts' writer given `limit` to write what waits; the saves still waiting then
/// are kept on disk for the next start (review 11 R11-3). Off the window's thread but at
/// closing.
fn settle_drafts(shared: &Shared, limit: std::time::Duration) {
    if !shared.drafts_writer.flush(limit) {
        let kept = shared.drafts_writer.keep_saves(&drafts_kept_path(), draft_stamp);
        eprintln!("sioul: {kept} draft save(s) still being written: kept for the next start");
    }
}

/// What writes one of the drafts' orders, on the drafts' writer's thread:
/// the draft's file, then its window told (`draft_written`) and the mailbox
/// shown again.
pub(crate) fn draft_work(qt: &QtThread, shared: &Arc<Shared>) -> crate::draftswriter::Work {
    use crate::draftswriter::Order;
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    Arc::new(move |order: Order| {
        let told = |id: String, what: &'static str, line: String, problem: bool| {
            let _ = qt.queue(move |mut sioul| sioul.as_mut().draft_written(QString::from(&id), QString::from(what), QString::from(&line), problem));
        };
        // A write that panics is said as a refusal, and the line goes on (review 11 R11-2).
        let (id, what) = (order.draft().to_string(), draft_said(&order));
        let written = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draft_write(&qt, &shared, order, &told)));
        if written.is_err() && !id.is_empty() {
            told(id, what, tr().text("task-save-failed-unknown", None), true);
        }
    })
}

/// What `draft_written` says of an order once written.
fn draft_said(order: &crate::draftswriter::Order) -> &'static str {
    use crate::draftswriter::Order;
    match order {
        Order::Save { .. } => "saved",
        Order::Attach { .. } => "attached",
        Order::Picture { .. } => "pictured",
        Order::Detach { .. } => "detached",
        Order::Closed { .. } => "closed",
        Order::Take => "taken",
        Order::Send { .. } => "sent",
        Order::Discard { .. } => "discarded",
        Order::Sign { .. } => "signing",
    }
}

/// One of the drafts' orders written, on the drafts' writer's thread.
fn draft_write(qt: &QtThread, shared: &Arc<Shared>, order: crate::draftswriter::Order, told: &dyn Fn(String, &'static str, String, bool)) {
    use crate::draftswriter::Order;
    match order {
        Order::Save { id, edit } => {
            let (line, problem) = match mail::save_draft(&edit) {
                Ok(line) => (line, false),
                Err(e) => (e, true),
            };
            told(id.clone(), "saved", line, problem);
            // What can be signed and encrypted for the recipients as saved, read here (keys,
            // the draft's file), never on the window's thread (review 11 R11-12).
            if let Some(protection) = mail::draft(&id).and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok()).map(|draft| draft["protection"].to_string()) {
                told(id, "protection", protection, false);
            }
            mail::show_mail(qt, shared);
        }
        Order::Attach { id, url } => {
            let problem = mail::attach(&id, &url).err();
            told(id, "attached", problem.clone().unwrap_or_default(), problem.is_some());
        }
        // The Markdown that names it, for its window to write in the text.
        Order::Picture { id, url, bytes } => match mail::text_picture(&id, &url, bytes) {
            Ok(line) => told(id, "pictured", line, false),
            Err(e) => told(id, "pictured", e, true),
        },
        Order::Detach { id, index, forwarded } => {
            let problem = mail::detach(&id, index, forwarded).err();
            if let Some(e) = &problem {
                tell(qt, shared, e.clone());
            }
            told(id, "detached", problem.clone().unwrap_or_default(), problem.is_some());
        }
        Order::Closed { id } => mail::closed(qt, shared, &id),
        Order::Take => crate::outside::take_now(qt, shared),
        // Signed with your security key: its band asked for, before the ten seconds of Undo
        // ("key", its JSON); else sent as last written ("sent", or what stops it).
        // Its window closed after Send (its `Closed` waiting behind): what stops it, or the key it
        // needs, said on the status line, since no window is left to say it (review 12 R12-3).
        Order::Send { id } => {
            // Whether its window closed is read once Send has run: a Close queued while it ran is
            // on the line by then (review 13 R13-4).
            let key = securitykey::for_draft(&id);
            if key.is_empty() {
                let problem = mail::send(qt, shared, &id);
                let closing = shared.drafts_writer.closing(&id);
                if closing && let Some(why) = &problem {
                    tell(qt, shared, say("compose-send-closed", &[("why", why.clone())]));
                }
                told(id, "sent", problem.clone().unwrap_or_default(), problem.is_some());
            } else {
                if shared.drafts_writer.closing(&id) {
                    tell(qt, shared, tr().text("compose-send-closed-key", None));
                }
                told(id, "key", key, false);
            }
        }
        Order::Discard { id } => mail::discard(qt, shared, &id),
        Order::Sign { id, mut pin } => securitykey::sign_and_send(qt, shared, &id, std::mem::take(&mut pin.0)),
    }
}

/// `update_weather`'s round, on its caller's thread (never the window's).
fn weather_round(qt: &QtThread, shared: &Arc<Shared>) {
    let config = load_config();
    let (Some(place), Some(latitude), Some(longitude)) = (config.weather.place.clone(), config.weather.latitude, config.weather.longitude) else {
        let _ = qt.queue(|mut sioul| sioul.as_mut().set_forecast(QString::default()));
        return;
    };
    let air_on = config.weather.air();
    let now = sioul_core::zone::now();
    let kept: Option<sioul_core::weather::Forecast> = crate::files::read_to_string(weather_cache()).ok().and_then(|t| serde_json::from_str(&t).ok());
    let kept_air: Option<sioul_core::air::AirForecast> = air_on.then(|| crate::files::read_to_string(air_cache()).ok().and_then(|t| serde_json::from_str(&t).ok())).flatten();
    let shown = move |forecast: &sioul_core::weather::Forecast, air: Option<&sioul_core::air::AirForecast>| {
        let view = sioul_core::weather::view(forecast, air, &sioul_core::zone::now(), tr());
        serde_json::json!({ "place": place, "view": view, "credit": tr().text("weather-credit", None), "air_on": air_on }).to_string()
    };
    if let Some(forecast) = kept.as_ref() {
        let line = shown(forecast, kept_air.as_ref());
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_forecast(QString::from(&line)));
    }
    let old = |fetched: i64| now.timestamp().as_second() - fetched >= WEATHER_FRESH;
    let stale = kept.as_ref().is_none_or(|f| old(f.fetched)) || (air_on && kept_air.as_ref().is_none_or(|a| old(a.fetched)));
    if !stale || offline() || shared.weather_fetching.swap(true, Ordering::Relaxed) {
        return;
    }
    let stamp = sioul_core::zone::now().timestamp().as_second();
    let write = |path: PathBuf, text: Result<String, serde_json::Error>| {
        if let Ok(text) = text {
            let _ = crate::files::create_dir_all(config::state_dir());
            let _ = crate::files::write(path, text);
        }
    };
    let fetched = sioul_sync::weather::forecast(latitude, longitude, stamp).ok().map(|mut new| {
        // What the plan times rides by stays as it was for a little wind (docs/tasks.md, "The wind on a ride").
        new.rides = sioul_core::ridewind::steady(kept.as_ref(), &new);
        new
    });
    if let Some(forecast) = fetched.as_ref() {
        write(weather_cache(), serde_json::to_string(forecast));
    }
    // The air in the same round, when it is asked for.
    let new_air = if air_on { sioul_sync::weather::air(latitude, longitude, stamp).ok() } else { None };
    if let Some(air) = new_air.as_ref() {
        write(air_cache(), serde_json::to_string(air));
    }
    if fetched.is_some() || new_air.is_some() {
        // The phone's card shows it too, hour by hour.
        crate::homecard::weather_seen(&shared.hours);
        if let Some(forecast) = fetched.as_ref().or(kept.as_ref()) {
            let line = shown(forecast, new_air.as_ref().or(kept_air.as_ref()));
            let _ = qt.queue(move |mut sioul| sioul.as_mut().set_forecast(QString::from(&line)));
        }
    }
    shared.weather_fetching.store(false, Ordering::Relaxed);
}

/// The time now: what it is for, and until when (docs/areas.md; `hours`).
pub(crate) fn mode_now(hours: &crate::hours::Hours) -> sioul_core::quiet::Mode {
    crate::hours::mode_now(hours)
}

/// Work time or quiet time, as the window shows it, at `now`, for `mode` as `hours::mode_at` made it then: it
/// reads files, so never on the window's thread (`nowkept` makes it).
pub(crate) fn mode_json_of(hours: &crate::hours::Hours, now: &jiff::Zoned, mode: &sioul_core::quiet::Mode) -> String {
    let config = load_config();
    let now = now.clone();
    let mode = mode.clone();
    let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
    let until = mode.until.as_ref().map(|z| sioul_core::quiet::until_text(tr(), z, &now)).unwrap_or_default();
    let mut args = sioul_core::i18n::args();
    args.set("until", until.clone());
    args.set("label", if mode.label.trim().is_empty() { "none".to_string() } else { mode.label.clone() });
    let reason = serde_json::to_value(&mode.reason).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    use sioul_core::quiet::Reason;
    let line = match mode.reason {
        Reason::NoHours | Reason::Working => String::new(),
        Reason::TimeOff => tr().text("mode-time-off", Some(&args)),
        Reason::WorkingLate => tr().text("mode-working-late", Some(&args)),
        Reason::WorkNow => tr().text("mode-work-now-line", Some(&args)),
        Reason::AdminTime => tr().text("mode-admin", Some(&args)),
        Reason::HouseholdTime => tr().text("mode-household", Some(&args)),
        // A day closed early: when work comes back.
        Reason::DoneForTheDay => tr().text("mode-quiet", Some(&args)),
        // Evenings, days without hours: leisure, until the next change.
        Reason::Evening | Reason::DayOff => tr().text("mode-leisure", Some(&args)),
        Reason::Meal => tr().text("mode-meal", Some(&args)),
        Reason::WindingDown => tr().text("mode-wind-down", Some(&args)),
        Reason::Nap => tr().text("mode-nap", Some(&args)),
        Reason::Sleep => tr().text("mode-sleep", Some(&args)),
        // The pauses (docs/pauses.md): which one, in its own words; the moved end was said once.
        Reason::FreeTime => tr().text(if sioul_core::pause::nothing_now(&overrides, &config.free_time) { "mode-free-time-nothing" } else { "mode-free-time" }, None),
        Reason::Paused => tr().text("mode-paused", None),
        Reason::Extended => String::new(),
        // A time for you (docs/areas.md, "Time for you"): its words, and its end only when something else begins then.
        Reason::ForYou => sioul_core::quiet::for_you_line(tr(), &mode, mode.until.as_ref().map(|at| crate::hours::mode_at(hours, at)).as_ref(), &now),
    };
    // Where this device, and not the hour, keeps what the time brings back: said after the
    // time's own sentence (docs/areas.md, "What each device is for").
    let line = match sioul_core::areafilter::device_line(tr(), &mode) {
        Some(device) if line.is_empty() => device,
        Some(device) => format!("{line} {device}"),
        None => line,
    };
    // The day closed today can be taken back, that day only.
    let today = overrides.closed_today(&now);
    // Which hours are set, and the night: the Porch asks for them while they are not.
    let set = |kind: &str| config.windows.iter().any(|w| w.kind() == kind);
    // A time for you going on, and the next one (docs/areas.md, "Time for you"); set apart: the macro below reaches its depth.
    let for_you = for_you_now(hours, &config, &now);
    let for_you_next = crate::hours::blocks(hours, &now).next_for_you(now.timestamp().as_second()).and_then(|at| jiff::Timestamp::from_second(at).ok()).map(|at| serde_json::json!({ "at": at.as_second(), "said": sioul_core::quiet::until_text(tr(), &at.to_zoned(now.time_zone().clone()), &now) }));
    let meal = crate::health::meal_moment(hours, &now);
    let now_card = crate::pauses::now_json(hours, &config, &overrides, &mode, &meal, &now);
    let dnd = crate::everywhere::moment(hours);
    let mut value = serde_json::json!({
        "quiet": mode.quiet,
        "sleep": mode.sleeps(),
        "time": mode.time.id(),
        "reason": reason,
        "until": until,
        "line": line,
        "hours": !config.week_hours().is_empty(),
        "work_hours": set("work"),
        "admin_hours": set("admin"),
        "night": crate::hours::night_set(hours),
        // Sharing set up here: the Porch offers to join your other devices while it is not.
        "shares": crate::share::configured(),
        "work_now": mode.reason == Reason::WorkNow,
        // "Work now" offered (a meal, Free time, leisure, admin's hours), and until when: "" when not.
        "work_now_until": sioul_core::quiet::work_now_until(&mode, &now).and_then(|end| jiff::Timestamp::from_second(end).ok()).map(|end| sioul_core::quiet::until_text(tr(), &end.to_zoned(now.time_zone().clone()), &now)).unwrap_or_default(),
        "today": today,
        // The work day or the day can be closed now (docs/reviews.md); nothing at work or asleep.
        "review": crate::reviews::offer_json(hours, &now, &mode),
        // Free time's choices and today's end of work (docs/pauses.md).
        "pauses": crate::pauses::moment(&config, &overrides, &now),
        // "I'm eating now": the meal going on, the one a press starts, today's meals (docs/health.md).
        "meal": meal,
        // The time for you going on: the person's words, and what they open when one was given (a note, a project…).
        "for_you": for_you,
        // The next time for you (docs/areas.md, "Time for you"): where an extension of work stops, said in its menu.
        "for_you_next": for_you_next,
        // Do-not-disturb on every device (docs/do-not-disturb.md): its switch and where it holds.
        "dnd": dnd,
        // Expecting a call, while a phone of yours screens calls (docs/android.md, "Calls").
        "calls": crate::calls::moment()
    });
    // Set apart, as the macro above reaches its depth: the bar's door and the card
    // « Maintenant » (docs/design.md, "The status line"), and do-not-disturb in the
    // bar's few words, "" while As usual.
    value["dnd_short"] = serde_json::Value::String(crate::pauses::dnd_short(&value["dnd"]));
    value["now"] = now_card;
    // The moment of a meal, a nap or the night: its state's words, what may be said (health in the plan).
    value["need"] = crate::health::need_moment(hours, &now);
    value.to_string()
}

/// The time for you going on at `now` (docs/areas.md, "Time for you"): its
/// words, and the address they open with its kind (`links::kind_of`), when
/// one of the settings gave one; none outside one. An event that counts as
/// time for you opens nothing here: its card is the agenda's.
fn for_you_now(hours: &crate::hours::Hours, config: &sioul_core::config::Config, now: &jiff::Zoned) -> serde_json::Value {
    let blocks = crate::hours::blocks(hours, now);
    let Some((block, _)) = blocks.for_you_at(now.timestamp().as_second()) else { return serde_json::Value::Null };
    let open = config.for_you.iter().find(|f| f.key() == block.key).map(|f| f.open.clone()).unwrap_or_default();
    serde_json::json!({ "words": block.name, "open": open, "kind": if open.is_empty() { serde_json::Value::Null } else { serde_json::to_value(sioul_core::links::kind_of(&open)).unwrap_or_default() } })
}

/// One making of the views, timed by step: the world read, the Porch's
/// messages gathered (what was read and triaged anew, `porch::GatherTimes`),
/// the Porch made, then the budgets (`views_line`). `porch_made` hears the
/// Porch as soon as it is made, before the budgets and the money lines,
/// which the Porch never waits for.
fn compute(shared: &Shared, porch_made: &dyn Fn(&str, &BTreeMap<String, ImapOrigin>)) -> Views {
    let began = std::time::Instant::now();
    if let Ok(mut made) = VIEWS_MADE.lock() {
        *made = Some(std::time::Instant::now());
    }
    // One look at the mail: the Porch, then the money lines, each message parsed once (`maildir::CardsKept`).
    let _cards = sioul_core::maildir::CardsKept::begin();
    let world = World::load();
    let world_in = began.elapsed();
    // Each account's mail as these views begin to read it: its next report that brings nothing leaves them be.
    note_mail_seen(&world.config);
    let now = sioul_core::zone::now();
    let hidden = mail::hidden_files(shared);
    let gathering = std::time::Instant::now();
    let (mut items, gathered) = world.gather_timed(&PorchState::load(&PorchState::default_path()));
    let gather_in = gathering.elapsed();
    items.retain(|t| t.card.path.as_ref().is_none_or(|p| !hidden.contains(p)));
    // Every message's notice, whatever the hour shows: what the words said of them are kept for (`notices::forget`).
    let notices: Vec<String> = items.iter().map(|t| sioul_core::notices::mail_id_of(&t.card)).collect();
    // Those read here: a day on, a Read word said of them gives way to their own \Seen (`notices::forget_read_mail`).
    let read_here: Vec<String> = items.iter().filter(|t| t.card.path.as_deref().is_some_and(|p| sioul_core::maildir::flags_of(p).contains('S'))).map(|t| sioul_core::notices::mail_id_of(&t.card)).collect();
    // The phone's home screen card: the Porch as each coming time will show it (homecard.rs).
    crate::homecard::porch_seen(&shared.hours, &items, &world.senders, world.store.as_ref());
    // What reaches you now (docs/attention.md): codes and what you sent
    // yourself always; the rest as its sender's row of the matrix says now
    // (shown, or shown without a word), Always through whatever their row, and
    // as its address is for (an address you did not say: work's) but for your
    // safe senders. No hours set: work and admin together.
    let mode = crate::hours::mode_at(&shared.hours, &now);
    // What these views read of the moment, kept for the minute, which makes them again only
    // when it moved since (`nowkept::Keeper::views_made`; review 44, R44-3).
    shared.now_kept.views_made(crate::nowkept::views_moment(&shared.hours, &mode, &now));
    {
        let area_of =|t: &sioul_core::porch::Triaged| t.card.account.as_deref().and_then(|id| world.config.account(id)).and_then(sioul_core::mailbox::said_area);
        let attention = sioul_core::attention::Attention::of(&world.config);
        let mut moment = crate::hours::attention_at(&shared.hours, &mode, &now);
        let always = sioul_core::everywhere::People::load(&sioul_core::everywhere::People::default_path());
        // "Show all mail now": every lane and address, at any hour, on this device, as
        // Reachable shows them, the blocked's apart (decision 12); it tells nothing (`mailnote`).
        moment.reachable |= shared.opened_anyway.load(Ordering::Relaxed);
        let words = sioul_core::words::Words::of(&world.config);
        items.retain(|t| attention.mail(t, &world.senders, &always, area_of(t), &words, &moment).shown);
    }
    // Asleep no project shows: what your senders wrote about one comes among the people you know.
    if mode.sleeps() {
        for t in &mut items {
            if matches!(t.lane, sioul_core::porch::Lane::Project(_)) {
                t.lane = sioul_core::porch::Lane::People;
            }
        }
    }
    // Reachable opens the Porch at any hour, its rest after a pause lifted too (decision 7).
    let opened = shared.opened_anyway.load(Ordering::Relaxed) || shared.reachable.load(Ordering::Relaxed);
    CODES_UNTIL.store(codes_until(&items), Ordering::Relaxed);
    let mut porch = view::porch(&items, &world.config, world.store.as_ref(), tr(), &now, opened || mode.quiet);
    porch.all = shared.opened_anyway.load(Ordering::Relaxed);
    // Each message's notice as the words said on any device leave it: the Porch shows the new ones.
    crate::notices::apply_mail(&mut porch, &notices, &read_here);
    // After a pause, the Porch rests until the next admin hours, unless opened (docs/pauses.md).
    crate::pauses::porch_rests(&mut porch, opened, &now);
    // The Porch's head keeps its own words (when it opens, while closed): what now is for is
    // the bar's door, never said again here (the redesign of « now », choice 21).
    // Closed, the Porch shows only codes: "Done for now" has nothing to close. It closes what this
    // device is for: an address that is another device's, shown here through a door ("Show all
    // mail now"), stays open on the device it is for (docs/areas.md, "Opened elsewhere"; review of
    // phase 2, M5). Nothing said of this device: every address, as before.
    let another = |t: &Triaged| t.card.account.as_deref().and_then(|id| world.config.account(id)).is_some_and(|account| crate::mail::read_here_only(account, &mode));
    let ours: Vec<Triaged> = items.iter().filter(|t| !another(t)).cloned().collect();
    let shown = if porch.open { PorchState::newest_shown(&ours) } else { BTreeMap::new() };
    // On a phone, a line on other apps' notifications held and come back (docs/android.md).
    let porch = crate::appnotes::with_line(json(&porch));
    porch_made(&porch, &shown);
    let porch_in = began.elapsed();
    let budgeting = std::time::Instant::now();
    let budgets = world.config.records_root().filter(|root| sioul_core::budget::Ledger::load(root).is_ok()).map_or_else(String::new, |root| {
        // The money read once (`movements::books`, made again only when a file changed).
        let words = sioul_core::words::Words::of(&world.config);
        let mut books = sioul_core::movements::books(&root, &words, now.date());
        let mut mail = world.mail_lines(&books.counted);
        // Money received through a processor, told by its own proven message, counts by itself as
        // its account's line (preset F.11, on until turned off in Rules): the books read again then.
        if sioul_core::wiring::call::preset_on(&world.config, sioul_core::wiring::declare::PROCESSOR_MAIL_COUNTED)
            && sioul_core::movements::acts::count_processor_mails(&root, &words, &mail, now.date(), &crate::notices::here_id()).is_ok_and(|n| n > 0)
        {
            books = sioul_core::movements::books(&root, &words, now.date());
        }
        // Mail about money that tells of a movement already counted joins it, without a question.
        let _ = sioul_core::movements::acts::join_mails(&root, &words, &mut mail, now.date());
        // Budgets shown by area, as the hours say or as you ticked (Mail's filter,
        // `areafilter`); a shortfall on an account shows whatever the filter;
        // every budget stays a choice for a line, whatever the hour (the owner's report of 4 November 2026).
        let (shown, filter) = crate::payments::budget_filter(&mode, now.timestamp().as_second());
        let store = sioul_core::movements::Store::load(&root).unwrap_or_default();
        let page = view::MoneyPage { ledger: &books.counted, bank: &books.bank, movements: &books.movements, mail: &mail, shown, own: filter.own, books: Some(&books), imports: &store.imports };
        let mut page = view::budgets_page(&page, tr(), now.date());
        // A budget that declares: its line from the books, as the declaration view says it.
        if let Some(line) = crate::books::overview_line(&world.config, &books, now.date()) {
            page.say_declared(&line);
        }
        page.filter = Some(filter);
        json(&page)
    });
    let statuses = shared.statuses.lock().map(|s| s.clone()).unwrap_or_default();
    let wanted = passwords_wanted(shared, &world.config);
    eprintln!("{}", views_line(world_in, gather_in, &gathered, porch_in, budgeting.elapsed()));
    Views {
        porch,
        budgets,
        accounts: json(&with_waiting(&world.config, view::accounts(&world.config, tr(), &statuses, &wanted))),
        blocked: json(&world.senders.blocked.entries()),
        shown,
    }
}

/// One making of the views' timing line (`compute`): counts and times only.
fn views_line(world: std::time::Duration, gather: std::time::Duration, gathered: &porch::GatherTimes, porch: std::time::Duration, budgets: std::time::Duration) -> String {
    format!(
        "sioul-perf: views: world read {} ms; {} inbox messages gathered in {} ms ({} cards read in {} ms, {} triaged in {} ms, the rest kept); the Porch sent {} ms after the making began; budgets {} ms",
        world.as_millis(),
        gathered.messages,
        gather.as_millis(),
        gathered.cards_read,
        gathered.read.as_millis(),
        gathered.triaged,
        gathered.triage.as_millis(),
        porch.as_millis(),
        budgets.as_millis()
    )
}

/// How long the views' jobs wait for the first frame at most (`start`), the
/// last view shown on a phone: a window that draws nothing yet (put away at
/// once) never holds them longer.
const JOBS_AFTER_FRAME_AT_MOST: std::time::Duration = std::time::Duration::from_millis(400);

/// The start's views' jobs (the Porch and the budgets, the contacts and the
/// agenda, the tasks), started once: at `start`, or with the first frame
/// when the last view shows meanwhile (`JOBS_AFTER_FRAME_AT_MOST` at most).
/// A budget's detail (`view::budget_detail`), "" when there is none: made off
/// the window's thread through `ask` ("budget-detail", BudgetDetail.qml).
/// It read the whole world before (`World::load`: every senders' list, the
/// persons, every address book) for the configuration alone, on the window's
/// thread, at each budget opened (perf, 16 December 2026).
pub(crate) fn budget_detail_view(id: &str, anchor: &str, step: &str) -> String {
    let config = load_config();
    let today = sioul_core::zone::now().date();
    let Some(root) = config.records_root().filter(|root| sioul_core::budget::Ledger::load(root).is_ok()) else { return String::new() };
    let books = sioul_core::movements::books(&root, &sioul_core::words::Words::of(&config), today);
    let Some(found) = books.counted.budgets.iter().find(|b| b.id == id) else { return String::new() };
    let anchor = anchor.parse().unwrap_or(today);
    json(&view::budget_detail(&books.counted, found, &books.movements, anchor, step, tr(), today))
}

/// The configuration brought to this version's shape, once per start, before
/// the views' jobs read it (`start`): off the window's thread.
fn migrate_at_start() {
    // Each secret bound to the servers the settings name, once per device (`sioul_sync::bound`):
    // first, before a watcher or an agent's change can read or move one.
    if let Err(e) = sioul_sync::bound::migrate_at(&config_path()) {
        eprintln!("sioul: {}", e.sentence(tr(), "bound"));
    }
    // Sites an older file kept among the accounts move to their own list, a copy kept beside, made once.
    if let Err(e) = config::migrate_sites_at_start(&config_path()) {
        eprintln!("{e}");
    }
    // The single share of your availability of before, read once as an availability of the list.
    crate::mirrors::migrate_at_start();
    // The matrix's row of the working day before, taken out of `[attention]` once (format 4).
    if let Err(e) = config::migrate_attention(&config_path()) {
        eprintln!("{e}");
    }
    // The call-back switches of Porch ⚙ ▸ Calls of before, carried once into their presets.
    if let Err(e) = config::migrate_presets(&config_path()) {
        eprintln!("{e}");
    }
    // Every availability's horizon of before a year, once (format 5, its own marker `[agenda] year_ahead`).
    if let Err(e) = config::migrate_horizons(&config_path()) {
        eprintln!("{e}");
    }
    // The flag of legs that are a step's time, read by nothing since decision (b) of review 21 (review 22 R22-22).
    let _ = crate::files::remove_file(sioul_core::config::state_dir().join("legs-as-steps"));
    // « Ménage » may be written where a domain is kept: the settings marked format 6, nothing moved (M2).
    if let Err(e) = config::migrate_household(&config_path()) {
        eprintln!("{e}");
    }
    // What AI agents reach on a profile from before 15 December 2026, kept as it was (rule 5).
    if let Err(e) = config::migrate_agents_defaults(&config_path()) {
        eprintln!("{e}");
    }
    // The persons' store found sound, witnessed (written by the sharing or an older Sioul, it had
    // none): lost later, it reads as lost, never as nobody (review 13 R13-1).
    sioul_core::persons::Persons::witness_sound(&sioul_core::persons::Persons::default_path());
}

pub(crate) fn start_jobs(qt: &QtThread, shared: &Arc<Shared>) {
    if shared.jobs_started.swap(true, Ordering::SeqCst) {
        return;
    }
    // What Sioul keeps in memory, by part, 30 s after the start and every ten minutes (perf.rs).
    crate::perf::watch_memory(Arc::downgrade(shared));
    show(qt, shared);
    pim::show_pim(qt, shared);
    work::show_work(qt, shared);
    // The sequences « Pas à pas » become routines, once, at the window's start (chores-routines R7; review 24 R24-1).
    work::convert_sequences(qt, shared);
}

/// Computes the views on a thread and shows them, unless newer ones came first.
#[track_caller]
pub(crate) fn show(qt: &QtThread, shared: &Arc<Shared>) {
    // Asked now: what was said before is in the next making (`changes::still_due`), hidden or not.
    shared.asked.views_now();
    crate::mailsearch::changed(qt, shared);
    // The window hidden in the tray, no other window of Sioul's open: the
    // Porch, the budgets and the accounts are made once it shows (`set_hidden`).
    if HIDDEN.load(Ordering::SeqCst) {
        shared.views_job.deferred.store(true, Ordering::SeqCst);
        // Shown again meanwhile, `set_hidden` having read `deferred` before it was
        // set here (the review of wt/perf, P2): made now, by whichever took it.
        if HIDDEN.load(Ordering::SeqCst) || !shared.views_job.deferred.swap(false, Ordering::SeqCst) {
            return;
        }
    }
    let qt = qt.clone();
    coalesced(shared, "views", |s| &s.views_job, move |shared| {
        // Your accounts first, while none is listed yet: the Porch below reads all the mail,
        // a minute and more on a slow disk, and Accounts said "No account yet" meanwhile (issue #6).
        let accounts = accounts_view(shared);
        let _ = qt.queue(move |mut sioul| {
            if sioul.accounts().is_empty() {
                sioul.as_mut().set_accounts(QString::from(&accounts));
            }
        });
        // One look at the mail for the Mail page and the Porch: the folder the
        // page shows (the inbox, most often) is parsed once for both, not once
        // each (the question was whether the phone parses each message once).
        let _cards = sioul_core::maildir::CardsKept::begin();
        // The triages the last run kept, before the first making: it triages only what changed since.
        crate::porchcopy::restore_once(shared);
        let generation = shared.generation.fetch_add(1, Ordering::Relaxed) + 1;
        // The Porch shown as soon as it is made, before the budgets and the Mail page's look.
        let early = qt.clone();
        let porch_made = move |porch: &str, shown: &BTreeMap<String, ImapOrigin>| {
            let (porch, shown) = (porch.to_string(), shown.clone());
            let _ = early.queue(move |mut sioul| {
                let shared = Arc::clone(&sioul.rust().shared.0);
                if shared.generation.load(Ordering::Relaxed) != generation || shared.shown_generation.fetch_max(generation, Ordering::Relaxed) > generation {
                    return;
                }
                if let Ok(mut kept) = shared.shown.lock() {
                    *kept = shown;
                }
                sioul.as_mut().set_porch(QString::from(&porch));
                crate::perf::filled(&shared.start, crate::perf::View::Porch, false);
                crate::lastview::fresh(&shared, crate::lastview::Part::Porch, &porch);
            });
        };
        let views = compute(shared, &porch_made);
        crate::porchcopy::made(shared);
        // The Mail page's look, after the Porch, asked of the mail job (17 December 2026): run
        // here as well, two looks of tens of seconds each went at once on a large profile, each
        // one's result thrown away as the other began (`mail_generation`), and the Mail page
        // stayed empty for minutes while this job held the Porch's next look behind it.
        mail::show_mail(&qt, shared);
        let _ = qt.queue(move |mut sioul| {
            let shared = Arc::clone(&sioul.rust().shared.0);
            // Only the newest: results queued while the window was frozen (a phone
            // with Sioul in the back) are not applied one after the other at its return.
            if shared.generation.load(Ordering::Relaxed) != generation || shared.shown_generation.fetch_max(generation, Ordering::Relaxed) > generation {
                return;
            }
            if let Ok(mut shown) = shared.shown.lock() {
                *shown = views.shown;
            }
            sioul.as_mut().set_porch(QString::from(&views.porch));
            crate::perf::filled(&shared.start, crate::perf::View::Porch, false);
            crate::lastview::fresh(&shared, crate::lastview::Part::Porch, &views.porch);
            sioul.as_mut().set_budgets(QString::from(&views.budgets));
            sioul.as_mut().set_accounts(QString::from(&views.accounts));
            sioul.as_mut().set_blocked(QString::from(&views.blocked));
            // Accounts added, renamed or removed: Android's share sheet follows (docs/android.md, "Sharing").
            if cfg!(target_os = "android") {
                crate::spawn_named("backend", || crate::outside::publish(false));
            }
        });
    });
}

/// Whether a panel open heard the answer of the sharing act `token` (`Sioul::share_heard`,
/// during `share_acted`), its mark taken out: asked once, as the signal returns.
fn answer_heard(shared: &Shared, token: &str) -> bool {
    shared.share_heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(token)
}

/// One of Settings ▸ Sharing's acts (`Sioul::share_act`), on the sharing acts' worker: it
/// waits for the exchange running (`share::quietly`, `after_exchange`), which held the
/// window's thread for seconds before (I/O audit #10); then what its old door did after it
/// (an exchange asked, the doses read again). What went wrong, "" for nothing.
fn share_act_made(qt: &QtThread, shared: &Arc<Shared>, act: &str, args: &serde_json::Value) -> String {
    let text = |key: &str| args[key].as_str().unwrap_or_default().to_string();
    let flag = |key: &str| args[key].as_bool().unwrap_or(false);
    let problem = match act {
        // One folder each, applied to the list as it is then (review 97 R97-1).
        "never-add" => crate::share::change_never(&text("folder"), true),
        "never-remove" => crate::share::change_never(&text("folder"), false),
        "stop" => crate::share::stop(&shared.hours, &shared.issues),
        "part" => crate::share::set_part(&shared.hours, &text("part"), flag("on")),
        "carried" => crate::share::set_notes_carried(&shared.hours, flag("carried")),
        "gone" => crate::share::confirm_gone(&text("store")),
        "medicines" => crate::share::take_out_medicines(&shared.hours, &text("file")),
        "withheld-out" => crate::share::take_out_withheld(&text("store")),
        "device-files" => crate::share::remove_device_files(&text("id")),
        other => {
            eprintln!("sioul: share: no act {other}");
            return String::new();
        }
    };
    match act {
        // The doses read what counts now; the server's copies go at the next sending.
        "device-files" => {
            crate::health::show_health(qt, shared);
            crate::share::exchange(qt, shared);
        }
        "never-add" | "never-remove" | "part" | "gone" | "medicines" | "withheld-out" if problem.is_empty() => crate::share::exchange(qt, shared),
        _ => {}
    }
    problem
}

/// A sender's standing changed (`senders::set_standing_of`, `set_person`), from the mail
/// acts' worker: its line said, the Porch and the agenda made again; nothing for "".
fn standing_said(qt: &QtThread, shared: &Arc<Shared>, line: String) {
    if line.is_empty() {
        return;
    }
    set_status(qt, line);
    show(qt, shared);
    pim::show_pim(qt, shared);
}

/// `Sioul::act_off`'s act, on the Porch's and the mailbox's acts' worker: what each old door did
/// on the window's thread (`answer_conflict`, `set_overlap_aside`, `spam_card_away`, `bring_back`),
/// its answer as that door's, as JSON.
fn act_off_made(qt: &QtThread, shared: &Arc<Shared>, act: &str, json: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let text = |key: &str| asked[key].as_str().unwrap_or_default().to_string();
    match act {
        "conflict" => {
            let answered = crate::pim::answer_conflict(qt, shared, &text("key"), &text("answer"));
            crate::agenda::show_agenda(qt, shared);
            answered
        }
        "aside" => {
            let problem = crate::pim::set_overlap_aside(&text("keys"));
            pim::show_pim(qt, shared);
            serde_json::json!({ "problem": problem }).to_string()
        }
        "spam-card" => {
            let said = crate::spam::card_away(&shared.hours, asked["again"].as_bool().unwrap_or(false));
            let status = crate::spam::status();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().spam_changed(QString::from(&status)));
            serde_json::json!({ "said": said }).to_string()
        }
        "bring-back" => work::bring_back(qt, shared, &text("uid")),
        // The phone's tab « Par application » (PhoneMessagesSetup.qml): its choices' file read
        // and written, Android asked for its SMS app, off the window's thread; your other
        // devices told at once when what travels changed.
        "phone-messages" => {
            let (answer, travels) = crate::phonemsgs::call(&shared.hours, &text("verb"), &asked["args"].to_string());
            if travels {
                crate::share::exchange(qt, shared);
            }
            answer
        }
        // What the Texts page and the Porch (PhoneMessagesSection.qml) write or open of your texts:
        // `texts::call`, your phone told at once of what travels.
        "texts" => {
            let (answer, travels) = crate::texts::call(&shared.hours, &text("verb"), &asked["args"].to_string());
            if travels {
                crate::share::exchange(qt, shared);
            }
            answer
        }
        // What a press reads or writes, its answer waited for: the letters' folder, made if it is
        // not there yet; the medicines for a doctor or a pharmacist, read only; a task as « How was
        // it? » reads it, and what it felt; an issued invoice's kept file, copied where invoices go.
        // « In writing » (WrittenKit.qml, PhraseButton.qml; `writtenkit::call`): notes read, a sheet
        // printed; your other devices told at once of a setting written.
        "written-kit" => {
            let (answer, travels) = crate::writtenkit::call(qt, shared, &text("verb"), &asked);
            if travels {
                let _ = qt.queue(|mut sioul| sioul.as_mut().config_changed(QString::from("written")));
                crate::share::exchange(qt, shared);
            }
            answer.to_string()
        }
        // Your own envelopes (EnvelopesSettings.qml; `writing::envelopes`): the settings read or written, the test sheet made.
        "letter-envelopes" => {
            let (answer, travels) = crate::writing::envelopes(&text("verb"), &asked);
            if travels {
                let _ = qt.queue(|mut sioul| sioul.as_mut().config_changed(QString::from("letters")));
                crate::share::exchange(qt, shared);
            }
            answer.to_string()
        }
        // « Hand over… » (HandOver.qml; `handover::call`): every tie read, a page written among the letters.
        "hand-over" => crate::handover::call(qt, shared, &text("verb"), &asked).to_string(),
        // « Show earlier versions » of what is sealed (StorePage.qml): its folders' lists read, a file put back.
        "store-versions" => {
            let answer = crate::storesettings::versions(&text("verb"), &asked);
            if answer["said"].is_string() {
                // Put back as if it came: each kind it holds said to its views, then to the other devices.
                if let Ok(mut kept) = shared.loaded.lock() {
                    *kept = None;
                }
                crate::changes::arrived_stores(qt, shared, &std::iter::once(crate::share::store_of(&text("path"))).collect());
                work::show_work(qt, shared);
                crate::share::exchange(qt, shared);
            }
            answer.to_string()
        }
        // « Correct… » on a letter (LetterRecordForm.qml): its record opened, read again, saved.
        "letter-record" => crate::letterrecord::call(qt, shared, &asked).to_string(),
        "letters-folder" => serde_json::json!({ "folder": crate::letters::folder() }).to_string(),
        // Whose contact card a message's sender has, or the cards to add them to (SenderCard.qml): read only.
        "sender-card" => crate::sendercard::call(shared, &text("verb"), &asked).to_string(),
        "health-professional" => crate::health::for_professional(&text("prescription")),
        "task-read" => work::task(shared, &text("uid")),
        "felt" => serde_json::json!({ "problem": work::set_felt(qt, shared, &text("uid"), &asked["felt"].to_string()) }).to_string(),
        "invoice-again" => crate::projects::invoice_again(&text("number")),
        // An S/MIME certificate no longer kept (Accounts ▸ Encryption, a message's full head).
        "smime-forget" => {
            let problem = crypto::forget_certificate(&text("fingerprint")).err().unwrap_or_default();
            let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
            serde_json::json!({ "problem": problem }).to_string()
        }
        // Several tasks or events changed in one act (the lists' selection bar, `batch::apply`):
        // every file read and written here, never on the window's thread (data-loss brief 3).
        "batch" => crate::batch::apply(qt, shared, &asked["things"].to_string(), &asked["asked"].to_string()),
        // A word said of a Porch row's notices, or taken back ("dismiss", "read", "done", "undo"):
        // the words' logs written, a message marked, off the window's thread (I/O audit, the
        // Porch's `notices(verb…)`).
        "notices" => notices_said(qt, shared, &text("verb"), &asked["asked"].to_string()),
        _ => serde_json::json!({ "problem": format!("{act}: not an act") }).to_string(),
    }
}

/// The acts of `Sioul::act_off` on a file chosen in a dialog, read or written, and a letter's page
/// rendered with its attachments (`chosen_act_made`).
const CHOSEN_ACTS: [&str; 9] = ["store-code-save", "pgp-import", "smime-import", "letters-add", "letters-link", "letter-look", "letter-attach", "letter-preview", "bank-import"];

/// `Sioul::act_off`'s act on a file chosen in a dialog, on a thread of its own (`CHOSEN_ACTS`):
/// a phone's document copied first (`chosen::take`, that copy gone once read), the file read,
/// what it gives answered as JSON; never on the window's thread (I/O on a thread of its own).
fn chosen_act_made(qt: &QtThread, shared: &Arc<Shared>, act: &str, json: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let text = |key: &str| asked[key].as_str().unwrap_or_default().to_string();
    match act {
        // A recovery code written where a dialog said, then read back ({ok, said}).
        "store-code-save" => crate::storegate::save_code(&text("url"), &text("code"), &text("pdf")).to_string(),
        // Keys imported from a file; the passphrase is used here and dropped with the act.
        "pgp-import" => match crypto::import(&text("url"), &text("passphrase")) {
            Ok(line) => {
                tell(qt, shared, line);
                let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
                serde_json::json!({ "problem": "" }).to_string()
            }
            Err(problem) => serde_json::json!({ "problem": problem }).to_string(),
        },
        // S/MIME certificates kept from a file; its password is used here and dropped with the act.
        "smime-import" => {
            let answer = match text("answer").as_str() {
                "own" => sioul_core::smime::Answer::Own,
                "authority" => sioul_core::smime::Answer::Authority,
                _ => sioul_core::smime::Answer::None,
            };
            let done = crypto::import_certificates(&text("url"), &text("password"), answer);
            if !done.said.is_empty() {
                tell(qt, shared, done.said);
                let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
            }
            serde_json::json!({ "problem": done.problem, "ask": done.ask, "authorities": done.authorities, "own": done.own }).to_string()
        }
        // Scans chosen here copied into the letters' folder, to be read at a coming minute.
        "letters-add" => serde_json::json!({ "said": crate::letters::add(&asked["files"].to_string()) }).to_string(),
        // Scans linked where they are, to be read at a coming minute; those a phone cannot link, given back.
        "letters-link" => {
            let (said, add) = crate::letters::link(&asked["files"].to_string());
            let _ = qt.queue(|mut sioul| sioul.as_mut().letters_changed());
            serde_json::json!({ "said": said, "add": add }).to_string()
        }
        "letter-look" => crate::writing::look(&text("id"), &text("source"), &text("url"), &text("pages")),
        // The page of a letter being written, rendered into the cache with its remarks, its
        // attachments read beside the letter.
        "letter-preview" => crate::writing::preview(&text("id"), &text("source")),
        // Each file attached in turn, each on the source the one before gave; the first that
        // fails stops the rest, the source as the ones before left it.
        "letter-attach" => {
            let (id, mut source) = (text("id"), text("source"));
            for item in asked["items"].as_array().into_iter().flatten() {
                let options = item["options"].to_string();
                let made: serde_json::Value = serde_json::from_str(&crate::writing::attach(&id, &source, item["url"].as_str().unwrap_or_default(), &options)).unwrap_or_default();
                let error = made["error"].as_str().unwrap_or_default();
                if !error.is_empty() {
                    return serde_json::json!({ "source": source, "error": error }).to_string();
                }
                source = made["source"].as_str().unwrap_or_default().to_string();
            }
            serde_json::json!({ "source": source, "error": "" }).to_string()
        }
        // A bank export taken in, as one account's when one is named; the budgets count its
        // movements, then the payments it matched are said, in that order.
        "bank-import" => {
            let (ok, said, paid) = if text("account").is_empty() { crate::bank::import(&text("file")) } else { crate::bank::import_into(&text("file"), &text("account")) };
            show(qt, shared);
            crate::projects::say_matched_payments(qt, shared, paid);
            serde_json::json!({ "ok": ok, "said": said }).to_string()
        }
        _ => serde_json::json!({ "problem": format!("{act}: not an act") }).to_string(),
    }
}

/// A word of the notices said or taken back (`notices::call`), its answer's JSON; a word said
/// or taken back sorts the Porch again and tells your other devices at once. Made by the
/// acts' worker (`act_off` "notices"), or where it is asked by a stand-in's door (`notices`).
fn notices_said(qt: &QtThread, shared: &Arc<Shared>, verb: &str, json: &str) -> String {
    let (answer, said) = crate::notices::call(qt, shared, verb, json);
    if said {
        show(qt, shared);
        crate::share::exchange(qt, shared);
    }
    answer
}

/// A calls' action (`calls::act`), made where it is asked (`calls_action`) or on its own thread
/// (`calls_act`); a number blocked: the table at once and your other devices told (the lists
/// travel), on a thread of their own.
fn calls_act_made(qt: &QtThread, shared: &Arc<Shared>, verb: &str, json: &str) -> String {
    let answer = crate::calls::act(verb, json);
    if answer.contains("\"shared\":true") {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("backend", move || {
            crate::calls::refresh(&shared.hours, true);
            crate::share::exchange(&qt, &shared);
        });
    }
    answer
}

/// Says a line of the person's own (`tell` too): the background's kind
/// cleared first, in the same closure, so that an answer in the very words of
/// the last background line (an act on an account meets its watcher's
/// problem: the same refusal, the same sentence) is the person's, and a
/// phone shows it, even when the line itself does not change (StatusLine.qml
/// `ownAnswer`; review 47, R47-1).
pub(crate) fn set_status(qt: &QtThread, line: String) {
    let _ = qt.queue(move |mut sioul| {
        sioul.as_mut().set_status_background(QString::default());
        sioul.as_mut().set_status(QString::from(&line));
    });
}

/// Says a background sync's line (an account's or a calendar's, said again
/// at each sync and kept on the account's card): `status_background`, then
/// `status`, one line, in one closure and in that order, so that the status
/// line knows its kind from the moment it says it, whether the accounts'
/// view came before or not (review 45, R45-1). On a phone, not while a line
/// said through `tell` is fresh (`said_lately`): there the background line
/// has no bar of its own anyway (its words stay on the card), and the bar of
/// the line said lately is not cut short (review 47, R47-1). It is dropped,
/// not put off. A computer's title bar never moves the page: it says the
/// line at once, as before review 47, since a lasting problem's watcher
/// reports once and then waits for the person (review 48, R48-3).
pub(crate) fn set_status_background(qt: &QtThread, shared: &Shared, line: String) {
    if cfg!(target_os = "android") && said_lately(shared) {
        return;
    }
    let _ = qt.queue(move |mut sioul| {
        sioul.as_mut().set_status_background(QString::from(&line));
        sioul.as_mut().set_status(QString::from(&line));
    });
}

/// What `side` ("mail", "dav") of `account` said in its report before
/// this one (`line`, kept in its place): the line `problem_over` may take
/// away, its own side's alone.
pub(crate) fn said_before(shared: &Shared, account: &str, side: &'static str, line: &str) -> Option<String> {
    shared.sync_lines.lock().ok().and_then(|mut lines| lines.insert((account.to_string(), side), line.to_string()))
}

/// An account's sync went through (mail, calendars or contacts): its own
/// problem's line (`was`, what its last report said), if the status line
/// still says it as a background line, goes, its kind first, then the line,
/// in one step, so that a phone raises no bar for the change and the title
/// bar says what now is for again (15dg: « … le serveur est injoignable »
/// stayed after the account synced fine). Compared by the line's words,
/// never by whether it was a problem: a server's wait is a background line
/// too. Another account's line, or a line of the person's, stays.
pub(crate) fn problem_over(qt: &QtThread, was: Option<String>) {
    let Some(was) = was.filter(|w| !w.is_empty()) else { return };
    let _ = qt.queue(move |mut sioul| {
        let (kind, line) = gone(Some(was.as_str()), &sioul.status_background().to_string(), &sioul.status().to_string());
        if kind {
            sioul.as_mut().set_status_background(QString::default());
        }
        if line {
            sioul.as_mut().set_status(QString::default());
        }
    });
}

/// What `problem_over` clears: (the kind, the line). The kind only when the
/// background line is the account's earlier line; the line only with it,
/// when the status still says those words.
fn gone(was: Option<&str>, background: &str, status: &str) -> (bool, bool) {
    match was {
        Some(was) if !was.is_empty() && background == was => (true, status == was),
        _ => (false, false),
    }
}

/// Whether a line was said through `tell` within `SAID_FOR`. Mostly the
/// person's answers, but `tell` also says news nobody asked for: rules' lines
/// as mail arrives, a calendar sync's news, what agents changed while the
/// window was closed, a move's line once its Undo ends. A sync's line waits
/// meanwhile only where `held` says so, and a line that waits is dropped.
pub(crate) fn said_lately(shared: &Shared) -> bool {
    shared.said_at.lock().ok().and_then(|s| *s).is_some_and(|at| at.elapsed() < SAID_FOR)
}

/// Whether a mail account's report gives way to a line said lately
/// (`lately`, `said_lately`), and is then dropped: there is no queue, and a
/// lasting problem's watcher reports once, then waits for the person (a
/// password given, « Sync now »). On a `phone` every such line gives way: a
/// problem or a server's wait has no bar of its own there (its words stay on
/// the account's card), and the bar of the line said lately is never cut
/// short (review 47, R47-1). A computer's title bar never moves the page: a
/// `problem` is said at once, as before review 47, and only a first fetch's
/// count and a server's wait give way (review 48, R48-3). Drafts a server
/// refused never give way (their caller's own test, R47-2).
fn held(phone: bool, lately: bool, problem: bool) -> bool {
    lately && (phone || !problem)
}

/// How long the accounts' reports answer « Sync now », in seconds: ten
/// minutes, past what one sync can wait before it reports (sioul-sync
/// imap.rs: `CONNECT`, 20 s, then a `COMMAND` of up to 60 s for each of the
/// greeting, STARTTLS, the sign-in, the capabilities and the folder, then a
/// batch's `FETCH`, 3 min), so that a sync that times out is still said
/// (review 49, R49-7: four minutes until then). Only each account's first
/// report counts, so a longer window adds no answer. Measured on the wall
/// clock, which goes on while a phone sleeps (an `Instant` stops then: a
/// press, the phone locked, unlocked hours later, and the return's syncs
/// were said as the answer; review 49, R49-1).
const ASKED_FOR: i64 = 10 * 60;

/// What « Sync now » asked (`sync_now`): when, the accounts that answered
/// since, and whether a line was said for it. Each account's first report
/// within `ASKED_FOR` that is trouble (offline, refused, timed out) is the
/// person's answer, said with the bar on a phone too, and so is the first
/// « done » if no line was said before it: one « done » per press, never
/// after another line, which it would cover (review 49, R49-7: the bar's text
/// changed once per calendar account). The reports of syncs nobody asked stay
/// background lines, folded on a phone (the owner's decision on review 47's
/// R47-4, 25 December 2026). Memory alone.
#[derive(Default)]
pub(crate) struct SyncAsked {
    at: Option<i64>,
    answered: BTreeSet<String>,
    said: bool,
}

impl SyncAsked {
    /// « Sync now » pressed at `now` (seconds of the wall clock): every account's next report answers it.
    pub(crate) fn ask(&mut self, now: i64) {
        *self = SyncAsked { at: Some(now), ..SyncAsked::default() };
    }

    /// The window put away (`going_away`): nothing asked any more; the syncs
    /// of its return are not answers to a press made before it went.
    pub(crate) fn forget(&mut self) {
        *self = SyncAsked::default();
    }

    /// Whether `account`'s report at `now` is said as the person's answer:
    /// its first since « Sync now », within `ASKED_FOR`. Trouble (a problem, a
    /// wait, drafts refused) is always said; one that went through only when
    /// no line was said for this press yet: one « done », never covering
    /// another account's trouble, which stays in the bar.
    pub(crate) fn answers(&mut self, account: &str, trouble: bool, now: i64) -> bool {
        let Some(at) = self.at else { return false };
        // Past the window, or the clock put back before the press: no longer an answer.
        if now.saturating_sub(at) >= ASKED_FOR || now < at {
            *self = SyncAsked::default();
            return false;
        }
        if !self.answered.insert(account.to_string()) {
            return false;
        }
        let first = !self.said;
        self.said = true;
        trouble || first
    }
}

/// Whether an account's report answers « Sync now » (`SyncAsked::answers`), now.
pub(crate) fn answers_asked(shared: &Shared, account: &str, trouble: bool) -> bool {
    shared.sync_asked.lock().is_ok_and(|mut asked| asked.answers(account, trouble, jiff::Timestamp::now().as_second()))
}

/// What the status line says once a mail folder was deleted with what it
/// held (`mailbox::delete_folder_with_all`): done, how many messages went
/// to the trash, or on Gmail that the labels alone went; stopped, why
/// (`stopped`), then what is already done, since what moved stays moved
/// (review-1 M3). `display`: the folder's name as you read it; `name`, its
/// server name.
pub(crate) fn folder_deleted_said(done: &sioul_sync::mailbox::Emptied, stopped: Option<String>, display: String, name: &str) -> String {
    let Some(why) = stopped else {
        return match (done.labels, done.moved) {
            (true, _) => say("folder-deleted-labels", &[("name", display)]),
            (false, 0) => say("folder-deleted", &[("name", display)]),
            (false, n) => say("folder-deleted-with", &[("name", display), ("n", n.to_string())]),
        };
    };
    let inside = done.deleted.iter().filter(|d| d.as_str() != name).count();
    // The folder itself gone, what failed after it (its list or its copy here) said after (review-3 M12).
    if done.deleted.iter().any(|d| d == name) {
        let gone = match (done.labels, done.moved) {
            (true, _) => say("folder-deleted-labels", &[("name", display)]),
            (false, 0) => say("folder-deleted", &[("name", display)]),
            (false, n) => say("folder-deleted-with", &[("name", display), ("n", n.to_string())]),
        };
        return [gone, why].join(" ");
    }
    let mut said = vec![why];
    if done.moved > 0 {
        said.push(say("folder-delete-moved", &[("n", done.moved.to_string())]));
    }
    if inside > 0 {
        said.push(say("folder-delete-gone", &[("n", inside.to_string())]));
    }
    said.join(" ")
}

/// Says what became of something you did; it stays a while (`SAID_FOR`).
pub(crate) fn tell(qt: &QtThread, shared: &Shared, line: String) {
    if let Ok(mut said) = shared.said_at.lock() {
        *said = Some(std::time::Instant::now());
    }
    set_status(qt, line);
}

/// Starts a watcher for every mail account that has none running.
pub(crate) fn start_watchers(qt: &QtThread, shared: &Arc<Shared>) -> usize {
    if offline() {
        return 0;
    }
    let accounts: Vec<Account> = load_config().accounts.into_iter().filter(Account::syncs).collect();
    let count = accounts.len();
    for account in accounts {
        start_watcher(qt, shared, account);
    }
    count
}

/// Syncs for the accounts not started yet this session: those another device's
/// settings just brought. One that stopped (a password refused) is not tried
/// again here: retries can lock an account.
pub(crate) fn start_new_watchers(qt: &QtThread, shared: &Arc<Shared>) {
    if offline() {
        return;
    }
    let seen = |id: &str| shared.statuses.lock().is_ok_and(|s| s.contains_key(id)) || shared.watchers.lock().is_ok_and(|w| w.contains_key(id)) || shared.dav_watchers.lock().is_ok_and(|w| w.contains_key(id));
    for account in load_config().accounts.into_iter().filter(|a| !seen(&a.id)) {
        if account.is_dav() {
            crate::pim::start_dav_watcher(qt, shared, account);
        } else if account.syncs() {
            start_watcher(qt, shared, account);
        }
    }
}

/// An account's password given on this device: tested with its server (its
/// mail, or its calendars and contacts), kept in the keyring, its sync started
/// again; `account_password_done` says how it went. `confirmed`: what its
/// dialog named that the password was not given for before (comma
/// separated, `AccountView::waiting`); anything else the settings name now
/// that it was not given for (changed while the dialog was open, by anyone)
/// stops it before the server is asked, named (`account_password_server`),
/// never bound (`sioul_sync::bound::not_confirmed`).
fn give_password(qt: &QtThread, shared: &Arc<Shared>, id: String, password: String, confirmed: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || {
        let config = load_config();
        let mut unnamed: Option<String> = None;
        let outcome = match config.every_account().find(|a| a.id == id).cloned() {
            None => Err(say("account-unknown", &[("id", id.clone())])),
            Some(mut account) => {
                let host = account.host.clone().unwrap_or_default();
                let password = sioul_sync::tidy_password(&host, &password);
                // Google's mail signed in with Google, given an app password
                // instead: tried as a password, then kept as one.
                let switched = !account.is_dav() && account.auth.as_deref() == Some("google");
                if switched {
                    account.auth = None;
                }
                // Only to what the dialog named, beyond what it was given for: Google's own two servers
                // need no naming when its app password replaces its sign-in.
                let named: Vec<String> = confirmed.split(',').map(str::trim).filter(|c| !c.is_empty()).map(str::to_string).collect();
                let google_own = switched && sioul_sync::bound::hosts_of(&account).iter().all(|h| h == sioul_sync::discover::GOOGLE_IMAP || h == sioul_sync::discover::GOOGLE_SMTP);
                let waiting = if google_own { Ok(None) } else { sioul_sync::bound::not_confirmed(&account, &named) };
                let waiting = match waiting {
                    Ok(None) => Ok(()),
                    Ok(Some(first)) => {
                        unnamed = Some(first.clone());
                        Err(sioul_sync::bound::unconfirmed_error(&first))
                    }
                    Err(e) => Err(e),
                };
                let tested = waiting.and_then(|()| if account.is_dav() {
                    let address = account.address.clone().unwrap_or_default();
                    let login = account.login().unwrap_or(address.as_str()).to_string();
                    sioul_sync::dav::test(&address, &login, &password, account.url.as_deref(), None).map(|_| ())
                } else {
                    sioul_sync::test(&account, &password).map(|_| ())
                });
                tested
                    .and_then(|()| secret::save(&account, &password))
                    .map_err(|e| e.sentence(tr(), &account.id))
                    .and_then(|()| if switched { config::set_auth(&config_path(), &account.id, None) } else { Ok(()) })
                    .map(|()| {
                        if switched {
                            // Its watcher signed in with Google: it goes, another starts below.
                            if let Some(control) = shared.watchers.lock().ok().and_then(|mut w| w.remove(&account.id)) {
                                control.stop();
                            }
                            let _ = sioul_sync::google::revoke_for(sioul_sync::google::Purpose::Mail, account.address.as_deref().unwrap_or(""));
                        }
                        account
                    })
            }
        };
        let problem = match outcome {
            Ok(account) => {
                want_password(&shared, &account.id, None);
                // Its last sync's lines, its calendars' in Agenda ⚙ too, in the one place (review 48, R48-6).
                forget_said(&shared, &account.id);
                if account.is_dav() {
                    crate::pim::start_dav_watcher(&qt, &shared, account);
                } else {
                    start_watcher(&qt, &shared, account);
                }
                String::new()
            }
            Err(e) => e,
        };
        let _ = qt.queue(move |mut sioul| {
            sioul.as_mut().set_form_busy(false);
            if problem.is_empty() {
                sioul.as_mut().set_status(QString::from(&say("account-password-kept", &[("account", id.clone())])));
            }
            if let Some(named) = unnamed {
                sioul.as_mut().account_password_server(QString::from(&id), QString::from(&named));
            }
            sioul.as_mut().account_password_done(QString::from(&id), QString::from(&problem));
        });
        show(&qt, &shared);
    });
}

/// A mail account's servers corrected (`sioul_sync::servers::correct`), then its sync started again
/// with them: the watcher of the former ones goes first. `account_servers_done` says how it went.
fn correct_servers(qt: &QtThread, shared: &Arc<Shared>, id: String, servers: sioul_sync::servers::Servers, password: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || {
        let problem = match sioul_sync::servers::correct(&config_path(), &id, &servers, &password, tr()) {
            Ok(account) => {
                if let Some(control) = shared.watchers.lock().ok().and_then(|mut w| w.remove(&account.id)) {
                    control.stop();
                }
                want_password(&shared, &account.id, None);
                forget_said(&shared, &account.id);
                if account.enabled {
                    start_watcher(&qt, &shared, account);
                }
                String::new()
            }
            Err(e) => e,
        };
        let _ = qt.queue(move |mut sioul| {
            sioul.as_mut().set_form_busy(false);
            if problem.is_empty() {
                sioul.as_mut().set_status(QString::from(&say("account-servers-kept", &[("account", id.clone())])));
            }
            sioul.as_mut().account_servers_done(QString::from(&id), QString::from(&problem));
        });
        show(&qt, &shared);
    });
}

/// A sending server typed in the form that adds a mail account.
struct Sending {
    host: String,
    /// None: the usual port for its encryption.
    port: Option<u16>,
    security: Security,
}

/// A mail account added: tested with its password (given, or, `None`, the one
/// its address's calendars and contacts use), then kept; its watcher started.
/// A sending server typed with it (`sending`) is signed in to as well before
/// anything is kept, then written with the account; without one, the
/// sending server is found at the first message sent.
#[allow(clippy::too_many_arguments)]
fn add_mail(qt: &QtThread, shared: &Arc<Shared>, address: String, host: String, port: u16, security: Security, login: String, password: Option<String>, sending: Option<Sending>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || {
        let config = load_config();
        // The same address may have calendars and contacts already: only its mail counts.
        let outcome = match config.every_account().find(|a| a.address.as_deref() == Some(address.as_str()) && matches!(a.kind, config::AccountKind::Imap | config::AccountKind::Jmap)) {
            Some(existing) => Err(say("account-address-exists", &[("address", address.clone()), ("id", existing.id.clone())])),
            None => {
                let password = match password {
                    Some(p) => Ok(p),
                    None => config
                        .every_account()
                        .find(|a| a.address.as_deref() == Some(address.as_str()) && a.kind == config::AccountKind::Dav)
                        .ok_or_else(|| say("account-unknown", &[("id", address.clone())]))
                        .and_then(|dav| secret::password(dav).map_err(|e| e.sentence(tr(), &dav.id))),
                };
                password.and_then(|password| {
                    let id = config.free_id(&address);
                    let mut account = Account::imap(&id, &address, &host, port, security, Some(&login));
                    if let Some(sending) = &sending {
                        account.smtp_host = Some(sending.host.clone());
                        account.smtp_port = sending.port;
                        account.smtp_security = sending.security;
                    }
                    let password = sioul_sync::tidy_password(&host, &password);
                    sioul_sync::test(&account, &password)
                        .map_err(|e| e.sentence(tr(), &id))
                        // The sending server typed: signed in to, nothing sent, before anything is kept.
                        .and_then(|_| if sending.is_some() { sioul_sync::send::test(&account, &password).map_err(|e| say("account-sending-refused", &[("problem", e.sentence(tr(), &id))])) } else { Ok(()) })
                        .and_then(|()| secret::save(&account, &password).map_err(|e| e.sentence(tr(), &id)))
                        // The account and its sending server, in one step.
                        .and_then(|()| config::add_imap_account(&config_path(), &account))
                        .map(|()| account)
                })
            }
        };
        let added = outcome.as_ref().ok().map(|a| say("account-added", &[("id", a.id.clone()), ("path", a.maildir_path().display().to_string())]));
        if let Ok(account) = outcome.as_ref() {
            start_watcher(&qt, &shared, account.clone());
        }
        let error = outcome.err();
        let _ = qt.queue(move |mut sioul| {
            sioul.as_mut().set_form_busy(false);
            match (added, error) {
                (Some(line), _) => {
                    sioul.as_mut().set_found(QString::default());
                    sioul.as_mut().set_scouted(QString::default());
                    sioul.as_mut().set_status(QString::from(&line));
                    sioul.as_mut().account_added();
                }
                (None, Some(e)) => sioul.as_mut().set_form_error(QString::from(&e)),
                (None, None) => {}
            }
        });
        show(&qt, &shared);
    });
}

/// The pace of an address: its own, else everyone's.
fn pace_of(config: &Config, account: &Account) -> std::time::Duration {
    let minutes = account.fetch_minutes.or(config.fetch_minutes).unwrap_or(config::DEFAULT_FETCH_MINUTES);
    std::time::Duration::from_secs(u64::from(minutes.max(1)) * 60)
}

/// Reachable begun or ended since the last look (a press here, one from
/// another device brought by the sharing, its end): the mail's pace and the
/// Porch follow. Each minute, and after a press.
pub(crate) fn follow_reachable(qt: &QtThread, shared: &Arc<Shared>) {
    let now = crate::everywhere::reachable(&shared.hours).is_some();
    if shared.reachable.swap(now, Ordering::Relaxed) != now {
        update_paces(shared);
        show(qt, shared);
    }
}

/// Real time past its end: the hours it was ticked in over (what now is for
/// changed), or its latest end come; off, the mail's pace and the Porch as
/// usual again, said in the status line. Each minute (`pauses::tick`).
pub(crate) fn follow_realtime(qt: &QtThread, shared: &Arc<Shared>) {
    if !shared.realtime.load(Ordering::Relaxed) {
        return;
    }
    let now = sioul_core::zone::now();
    let ticked = shared.realtime_hours.lock().map(|h| h.clone()).unwrap_or_default();
    let hours_over = !ticked.is_empty() && ticked != crate::everywhere::realtime_hours(&shared.hours, &now);
    if !hours_over && !realtime_over(true, shared.realtime_until.load(Ordering::Relaxed), now.timestamp().as_second()) {
        return;
    }
    if let Ok(mut hours) = shared.realtime_hours.lock() {
        hours.clear();
    }
    shared.realtime.store(false, Ordering::Relaxed);
    shared.realtime_until.store(0, Ordering::Relaxed);
    update_paces(shared);
    let _ = qt.queue(|mut sioul| {
        sioul.as_mut().set_realtime(false);
        sioul.as_mut().set_status(QString::from(&tr().text("realtime-ended", None)));
    });
    show(qt, shared);
}

/// Whether Real time, on or not, is past its end now (`until`, 0 none).
pub(crate) fn realtime_over(on: bool, until: i64, now: i64) -> bool {
    on && until > 0 && now >= until
}

/// Gives every running watcher its pace from the configuration, and real time.
pub(crate) fn update_paces(shared: &Shared) {
    let config = load_config();
    // Mail every minute: the Real time box, or while Reachable lasts (decision 11).
    let realtime = shared.realtime.load(Ordering::Relaxed) || shared.reachable.load(Ordering::Relaxed);
    let Ok(watchers) = shared.watchers.lock() else { return };
    for account in config.accounts.iter() {
        if let Some(control) = watchers.get(&account.id) {
            control.set_pace(pace_of(&config, account));
            control.set_realtime(realtime);
        }
    }
}

pub(crate) fn start_watcher(qt: &QtThread, shared: &Arc<Shared>, account: Account) {
    let control = Arc::new(Control::default());
    control.set_pace(pace_of(&load_config(), &account));
    control.set_realtime(shared.realtime.load(Ordering::Relaxed) || shared.reachable.load(Ordering::Relaxed));
    {
        let Ok(mut watchers) = shared.watchers.lock() else { return };
        // Being removed: its mail is deleted once its watcher has ended, and none starts again.
        if shared.removing.lock().is_ok_and(|removing| removing.contains(&account.id)) {
            return;
        }
        if let Some(running) = watchers.get(&account.id) {
            // Already watching: fetch now instead, a refused password tried again too.
            running.retry();
            return;
        }
        watchers.insert(account.id.clone(), Arc::clone(&control));
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("mail-watch", move || {
        match secret::password(&account) {
            Ok(password) => sioul_sync::watch(&account, &password, &control, |result| reported(&qt, &shared, &account, result)),
            Err(e) => reported(&qt, &shared, &account, Err(e)),
        }
        // Nothing of it writes any more: a removal waiting to delete its mail goes on (`outlook::remove`).
        control.end();
        // Gone, unless another watcher replaced this one meanwhile.
        if let Ok(mut watchers) = shared.watchers.lock()
            && watchers.get(&account.id).is_some_and(|c| Arc::ptr_eq(c, &control))
        {
            watchers.remove(&account.id);
        }
    });
}

/// The mail accounts whose sync ended (a password asked for a server it was
/// never given for, among others) started again once every server they name
/// is one their password was given for (`sioul_sync::bound::check`): after a
/// change of the settings is put back (an agent's server setting undone),
/// so that the card stops asking without « Sync now ». A password refused
/// stays unsent (`hostclock`). I/O on a thread of its own.
pub(crate) fn restart_cleared_watchers(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || {
        for account in load_config().accounts.into_iter().filter(|a| a.enabled && a.syncs()) {
            let running = shared.watchers.lock().is_ok_and(|w| w.contains_key(&account.id));
            if !running && sioul_sync::bound::check(&account).is_ok() {
                forget_said(&shared, &account.id);
                start_watcher(&qt, &shared, account);
            }
        }
    });
}

/// Forgets what an account's last sync said, its mail's or its calendars'
/// (`statuses`, `dav_said`): an account switched off says nothing on its card
/// nor in the warm dot on Accounts (review 45, R45-2), and its problems close
/// (`issues`, which waits for nothing). Memory alone.
pub(crate) fn forget_said(shared: &Shared, id: &str) {
    shared.issues.off(id);
    if let Ok(mut statuses) = shared.statuses.lock() {
        statuses.remove(id);
    }
    if let Ok(mut lines) = shared.sync_lines.lock() {
        lines.retain(|(account, _), _| account != id);
    }
    if let Ok(mut said) = shared.dav_said.lock() {
        said.remove(id);
    }
}

/// Notes whether an account's password is wanted after what its sync said
/// (`error`: None when it went through, or a password was given): none
/// here, or refused. Its card then offers to give one, prominently.
pub(crate) fn want_password(shared: &Shared, id: &str, error: Option<&SyncError>) {
    if let Ok(mut wanted) = shared.password_wanted.lock() {
        note_wanted(&mut wanted, id, error);
    }
}

/// `want_password`'s rule: a refused password (or none kept) is wanted until
/// a sync goes through or a password is given. Any other error leaves it as
/// it was: until 9 December 2026 any report cleared it (a network error, a
/// wait asked by the server after "Sync now"), and a card still saying the
/// password was refused offered no Password… (a Yahoo account, locked out).
pub(crate) fn note_wanted(wanted: &mut BTreeSet<String>, id: &str, error: Option<&SyncError>) {
    match error {
        Some(e) if e.wants_password() => {
            wanted.insert(id.to_string());
        }
        Some(_) => {}
        None => {
            wanted.remove(id);
        }
    }
}

/// The accounts whose password is wanted now: none kept here, or refused,
/// by their last sync, or by any other request at any of their servers
/// (sending, a search, a move, another process: `hostclock`, which a
/// restart keeps), so that the person can always give it again.
pub(crate) fn passwords_wanted(shared: &Shared, config: &Config) -> BTreeSet<String> {
    let mut wanted = shared.password_wanted.lock().map(|w| w.clone()).unwrap_or_default();
    let refused = sioul_sync::hostclock::logins_refused();
    wanted.extend(config.every_account().filter(|a| sioul_sync::hostclock::refuses(a, &refused)).map(|a| a.id.clone()));
    wanted
}

/// Whether a mail account's report, said in the status line, is a background
/// line (`set_status_background`): its sync's problem or its server's wait,
/// each said again at each sync and kept on the account's card. What a report
/// that went through says is news, said once: a first fetch's count, and the
/// words of a server that refused to keep a draft (`sync-drafts-refused`,
/// `draftserver::finish` says each refusal once, and the next report's
/// « Synced at … » replaces it on the card): those show (review 47, R47-2).
fn said_in_background(result: &Result<Report, SyncError>) -> bool {
    result.is_err()
}

/// What a watcher said: the account's status, the provider's id to learn,
/// notifications for new codes, and the views again.
fn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<Report, SyncError>) {
    crate::issues::mail(&shared.issues, account, &result);
    let (line, problem) = match &result {
        Ok(report) if report.first => {
            let mut args = tr().counted(report.new.len());
            args.set("account", account.id.clone());
            args.set("days", account.sync_days.unwrap_or(config::DEFAULT_SYNC_DAYS));
            (tr().text("sync-first", Some(&args)), false)
        }
        Ok(_) => (say("ui-synced-at", &[("time", sioul_core::zone::now().strftime("%H:%M").to_string())]), false),
        // The server asked Sioul to wait: said calmly, with the time it tries again, never as a problem.
        Err(e) => (e.sentence(tr(), &account.id), !matches!(e, SyncError::Wait { .. })),
    };
    // A server that refused to keep a draft in its Drafts folder (`draftserver`): said once, here.
    let line = match &result {
        Ok(report) if !report.drafts_refused.is_empty() => format!("{line} {}", say("sync-drafts-refused", &[("words", report.drafts_refused.join("; "))])),
        _ => line,
    };
    let lasting = result.as_ref().err().is_some_and(SyncError::is_lasting);
    if let Ok(mut statuses) = shared.statuses.lock() {
        statuses.insert(account.id.clone(), (line.clone(), problem, lasting));
    }
    // Gone through: its mail's own problem's line leaves the title bar, if it still says it (15dg).
    let was = said_before(shared, &account.id, "mail", &line);
    if result.is_ok() {
        problem_over(qt, was);
    }
    want_password(shared, &account.id, result.as_ref().err());
    // Whether this device fetches the account now, for its claim on the sorting (`sorting`).
    crate::sorting::fetched(&shared.sorting, &account.id, result.is_ok());
    let refused_drafts = matches!(&result, Ok(report) if !report.drafts_refused.is_empty());
    // The first report since « Sync now » is the person's answer, whatever it says (R47-4),
    // said as `tell` says (the kind cleared, the bar shown on a phone too, never held back),
    // and before the report's own news (the rules' lines, older mail waiting for room), which
    // follow it and are not covered by it (review 49, R49-3), as a calendar account's report does.
    let told = answers_asked(shared, &account.id, result.is_err() || refused_drafts);
    if told {
        tell(qt, shared, line.clone());
    }
    if told && (result.is_err() || refused_drafts) {
        shared.refresh.problem(&line);
    }
    if let Ok(report) = &result {
        if !report.new.is_empty() {
            learn(qt, shared, &account.id);
        }
        let arrived: Vec<PathBuf> = report.new.iter().chain(&report.elsewhere).cloned().collect();
        // GitHub's notification mail, to its issue's task (this device's own list).
        tie_github(&arrived);
        // Its ties to projects, the tasks the projects' routes make of it, and your rules, each
        // once: the one function every device runs when mail arrives (`arrivals`), the phone's
        // background step and `sioul watch` too; never a task nor a rule's act at a first fetch.
        crate::arrivals::in_window(qt, shared, &arrived, report.first);
        // Proven mail your provider put in Spam, as it arrives there: brought back as the
        // matrix's row says, with Undo (`mail::bring_back`); never at an address's first fetch.
        if !report.first && !report.elsewhere.is_empty() {
            let (qt, shared, account, files) = (qt.clone(), Arc::clone(shared), account.clone(), report.elsewhere.clone());
            crate::spawn_named("backend", move || {
                crate::mail::bring_back(&qt, &shared, &account, &files);
            });
        }
        // Older mail waits for room: said once a session, calmly.
        if report.held_back
            && shared.held_back.lock().is_ok_and(|mut said| said.insert(account.id.clone()))
        {
            let free = sioul_sync::disk::space(&account.maildir_path()).map_or(0, |(free, _)| free);
            set_status(qt, say("sync-held-back", &[("account", account.id.clone()), ("free", tr().decimal((free as f64 / f64::from(1u32 << 30)) as f32))]));
        }
        if !report.first && !report.new.is_empty() {
            notify_codes(&shared.hours, &report.new);
            sort_on_server(qt, shared, account, report.new.clone());
            // New mail your lists let through now, once per batch (docs/porch.md,
            // "Notifications"); what your filter flagged or moves is never told; what
            // a mail filter would take waits for it (told after, if it could not act).
            let window = crate::mailnote::Window { active: shared.active.load(Ordering::Relaxed) };
            crate::mailnote::arrived_in_window(&shared.hours, window, &account.id, &report.new, report.first);
        } else if !report.first && (crate::filters::due(account) || crate::sorting::takes_over(&shared.sorting, account, shared.active.load(Ordering::Relaxed))) {
            // Nothing new, but a filter's failure to try again, another device's mark to look at again,
            // this device's word in the logbook of claims (an automatic reply rule on, sharing set up),
            // or what came while another device sorted this account, which stopped (`sorting`).
            sort_on_server(qt, shared, account, Vec::new());
        }
        read_shielded(qt, &account.id);
    }
    // A line said lately through `tell` is not cut short by what `held` lets wait: on a phone
    // every line of a sync, on a computer its news and a server's wait, never its problem
    // (review 48, R48-3). What waits is dropped: its words are on the account's card. Drafts a
    // server refused are said once: never held back (R47-2).
    let quiet = held(cfg!(target_os = "android"), said_lately(shared), problem) && !refused_drafts;
    // A routine fetch is a past event: the refresh button's tip says it, never the status line,
    // which keeps what now is for in sight (the redesign of « now », choice 9).
    let routine = matches!(&result, Ok(report) if !report.first && report.drafts_refused.is_empty());
    let background = said_in_background(&result);
    let _ = qt.queue(move |mut sioul| {
        if routine {
            sioul.as_mut().set_synced(QString::from(&line));
        } else if !quiet && !told {
            // Its kind first, with the line itself, as `set_status_background` does (R45-1);
            // news (a first fetch's count, drafts refused) clears it, as `set_status` does (R47-1).
            if background {
                sioul.as_mut().set_status_background(QString::from(&line));
            } else {
                sioul.as_mut().set_status_background(QString::default());
            }
            sioul.as_mut().set_status(QString::from(&line));
        }
    });
    // The refresh button turns until every side of every account has answered.
    shared.refresh.answered(&crate::refresh::Of::Mail(account.id.clone()));
    let unchanged = matches!(&result, Ok(report) if !report.first && report.new.is_empty() && report.elsewhere.is_empty() && !report.held_back);
    if mail_as_before(&account.id, &account.maildir_path(), unchanged && !problem) {
        // The Porch as it stands: its accounts' lines alone said again ("Synced at 14:05").
        let accounts = accounts_view(shared);
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_accounts(QString::from(&accounts)));
        return;
    }
    // Several accounts report together (the start, a return): their changes made into the views once.
    // Sure to be asked within REPORTS_GATHER: the ties this report made (`tie_github`, `arrivals`)
    // are in that making, and the changes' settle makes no second one for them (review 44, R44-1).
    shared.asked.views_now();
    let (later, views) = (qt.clone(), Arc::clone(shared));
    settled(&shared.reports_settling, REPORTS_GATHER, move || show(&later, &views));
}

/// How often the views are made again at least while mail accounts report
/// with nothing new (seconds): each account reports every five minutes
/// (IDLE's renewal, `sioul_sync::fetch`), which made the Porch again for each
/// one, a second each time with some thousands of messages in the inboxes
/// (the one-time codes that expire, the hours, read on the clock). Now once in
/// five minutes for them all, and at once when one brought anything.
const VIEWS_AGAIN: u64 = 5 * 60;

/// When the views were last made (`compute`), and each account's mail as its
/// last report left it (`mail_as_before`).
static VIEWS_MADE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static MAIL_SEEN: Mutex<BTreeMap<String, Vec<(PathBuf, Option<std::time::SystemTime>)>>> = Mutex::new(BTreeMap::new());

/// Whether an account's report leaves the views as they are: it brought
/// nothing new and nothing went wrong (`quiet`), its Maildir is as its last
/// report left it (each folder's `new` and `cur` by their times, which move
/// when a message comes, goes, or changes its flags: what the report's
/// look at the server's flags did), and the views were made less than
/// `VIEWS_AGAIN` ago. Its Maildir as now is noted whatever.
fn mail_as_before(account: &str, root: &Path, quiet: bool) -> bool {
    let same = mail_unchanged(account, root);
    quiet && same && views_recent(VIEWS_MADE.lock().ok().and_then(|made| *made))
}

/// Whether the views were made less than `VIEWS_AGAIN` ago, half a minute
/// spared: an account's next report comes five minutes and its fetch after
/// the last, and a making begun after a long mail look must not make that
/// report the one passed over (the review of wt/perf, P3).
fn views_recent(made: Option<std::time::Instant>) -> bool {
    made.is_some_and(|made| made.elapsed().as_secs() < VIEWS_AGAIN - 30)
}

/// When the first one-time code shown on the Porch stops being one (Unix
/// seconds; 0: none shown), as the last making found it: the minute's tick
/// makes the Porch again then, rather than at the next mail report.
static CODES_UNTIL: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// The first time a code of `items` in "Right now" expires (`porch::expired`'s rule); 0: none.
fn codes_until(items: &[Triaged]) -> i64 {
    items.iter().filter(|t| t.lane == sioul_core::porch::Lane::RightNow).filter_map(|t| t.code.as_ref().zip(porch::sent(&t.card)).map(|(code, sent)| sent + i64::from(code.lasts_minutes()) * 60 + 1)).min().unwrap_or(0)
}

/// Each syncing account's Maildir noted as the views begin to read it
/// (`compute`), as a report notes it (`mail_unchanged`): the first report of
/// an account in this process, with nothing new and its Maildir as these
/// views read it, then leaves the views as they are, as any later report
/// does. Until 16 December 2026 each account's first report made them again,
/// since nothing was noted yet: at a phone's start, five accounts' first
/// reports made the Porch again four times within a second of its first
/// making (2.3 s), for nothing.
fn note_mail_seen(config: &Config) {
    for account in config.accounts.iter().filter(|a| a.syncs()) {
        let _ = mail_unchanged(&account.id, &account.maildir_path());
    }
}

/// How long the views wait after a mail report that changes them, so that
/// the reports of several accounts, which come together at the start and on
/// each return, make them once (`settled`).
const REPORTS_GATHER: std::time::Duration = std::time::Duration::from_millis(300);

/// `then` run once `after` the first of a burst of calls, on a thread of its
/// own: the calls made meanwhile (while `waiting` is set) are the same run.
/// Whether this call began the wait.
pub(crate) fn settled(waiting: &Arc<AtomicBool>, after: std::time::Duration, then: impl FnOnce() + Send + 'static) -> bool {
    if waiting.swap(true, Ordering::SeqCst) {
        return false;
    }
    let waiting = Arc::clone(waiting);
    crate::spawn_named("backend", move || {
        std::thread::sleep(after);
        waiting.store(false, Ordering::SeqCst);
        then();
    });
    true
}

/// Whether an account's Maildir is as its last look left it; noted as it is now.
fn mail_unchanged(account: &str, root: &Path) -> bool {
    let time = |path: PathBuf| {
        let time = crate::files::metadata(&path).and_then(|m| m.modified()).ok();
        (path, time)
    };
    let mut now = vec![time(root.to_path_buf())];
    for local in sioul_core::mailcache::folders(root) {
        let folder = root.join(&local);
        now.extend([time(folder.join("new")), time(folder.join("cur"))]);
    }
    MAIL_SEEN.lock().map(|mut seen| seen.insert(account.to_string(), now.clone()).is_some_and(|before| before == now)).unwrap_or(false)
}

/// After a fetch of `account` (`new`: its inbox's arrivals, maybe none), on a
/// thread of its own (it reaches the server; this is the watcher's): its
/// topics judged here; then, when this device sorts the account now (a
/// phone sorts first: `sorting`), what your own spam filter moves, as you
/// chose, into the Junk folder, and your mail filters (docs/client.md,
/// "Filters"), on the arrivals still unread and what waits for another
/// look, never on what the spam filter reviews. What a filter could not act
/// on is told as new mail, and why said in the status line; the Porch is
/// read again when something moved.
fn sort_on_server(qt: &QtThread, shared: &Arc<Shared>, account: &Account, new: Vec<PathBuf>) {
    let (account, qt, shared) = (account.clone(), qt.clone(), Arc::clone(shared));
    let window = crate::mailnote::Window { active: shared.active.load(Ordering::Relaxed) };
    crate::spawn_named("backend", move || {
        // Mail's topics: the new mail judged by the topics' table (docs/topics.md, "The model").
        if crate::topics::after_fetch(&account, &new) > 0 {
            crate::mail::show_mail(&qt, &shared);
        }
        // The sorting on the server, the one the phone's background step runs too (`sorting`): forged mail
        // first, into its folder when the account says so (docs/porch.md, "Forged mail"), never judged as
        // spam, each move said with Undo, which brings it back as your word that it is genuine; only once an
        // exchange asked now read every device's latest words (review of the second build, SF3).
        // Forged mail left where it arrived for want of the words is said in the status line (third review, 9).
        let sorted = crate::sorting::after_fetch(&shared.sorting, &account, &new, false, window.active, || crate::share::words_read_now(&qt, &shared));
        let forged = sorted.forged.moved_or_said(&qt);
        if !forged.is_empty() {
            let line = crate::mail::forged_moved_line(&account, &forged);
            let (account, forged) = (account.clone(), forged.clone());
            crate::mail::offer_back(&qt, &shared, line, move |_, _| crate::spam::forged_back(&account, &forged));
        }
        // What this device moved there that you said since is genuine, elsewhere: back where it came from,
        // whoever sorts the account now, the move having been this device's (third review, 6).
        let (moved, filtered) = (sorted.moved + crate::spam::forged_bring_back(&account), sorted.filtered);
        // Each act its own line and its own Undo (`filters::told`).
        for told in crate::filters::told(&filtered) {
            match told {
                crate::filters::Told::Say(line) => set_status(&qt, line),
                // Mail a rule put in the trash: Undo puts it back, while it is where the rule left it.
                crate::filters::Told::UndoTrash(line) => {
                    let (trashed, account) = (filtered.trashed.clone(), account.clone());
                    crate::mail::offer_back(&qt, &shared, line, move |_, _| crate::filters::untrash(&account, &trashed));
                }
                // Mail's filters made rules: Undo puts them back as filters, kept so until « Make them rules ».
                crate::filters::Told::UndoFilters(line) => {
                    let Some(fold) = filtered.filter_fold.clone() else { continue };
                    crate::mail::offer_back(&qt, &shared, line, move |_, _| crate::filters::unfold(&fold));
                }
                // Projects' routes made rules: Undo takes the rules out and keeps them routes.
                crate::filters::Told::UndoRoutes(line) => {
                    let Some(fold) = filtered.route_fold.clone() else { continue };
                    crate::mail::offer_back(&qt, &shared, line, move |_, _| crate::filters::unfold_routes(&fold));
                }
                // The budgets' mail rules made rules: Undo puts them back in the budgets' file, kept there.
                crate::filters::Told::UndoFold(line) => {
                    let Some(fold) = filtered.budget_fold.clone() else { continue };
                    crate::mail::offer_back(&qt, &shared, line, move |_, _| crate::ledger::unfold_mail_rules(&fold));
                }
            }
        }
        crate::mailnote::unfiltered_in_window(&shared.hours, window, &account.id, &filtered.tell);
        if moved + filtered.acted > 0 {
            show(&qt, &shared);
        }
    });
}

/// GitHub's notification mail, tied to its issue's task (`github::tie_mail`):
/// only what this adds, under the file's lock. Ties to projects are made with
/// every device's arrival (`arrivals`). It asks no views itself: its one
/// caller, an account's report that brought mail, makes them a moment after
/// (`reported`, `REPORTS_GATHER`), with these ties (review 44, R44-1).
fn tie_github(files: &[PathBuf]) {
    if files.is_empty() {
        return;
    }
    let config = load_config();
    let path = sioul_core::links::LocalLinks::default_path();
    let mut ties = sioul_core::links::LocalLinks::load(&path);
    let before = ties.links.len();
    crate::github::tie_mail(&config, files, &mut ties);
    let _ = sioul_core::links::LocalLinks::add_all(&path, &ties.links[before..]);
}

/// A project's routes changed: the mail already here that only its text or an
/// attachment ties to it, tied now, on a thread (routes on the sender and the
/// subject are matched again each time the project shows). Each message as
/// the Porch takes it (`porch::Gate`): never one it sets aside (a blocked
/// sender, forged, a borrowed name, spam a route does not protect). Once
/// tied, the Porch made again: those messages now come under the project
/// (review 44, R44-1: the minute no longer makes the views whatever).
fn retie_project(qt: &QtThread, shared: &Arc<Shared>, id: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || {
        let config = load_config();
        let Some(project) = config.places().and_then(|places| ProjectStore::open(&places).ok()).and_then(|s| s.get(&id).cloned()) else { return };
        let routes: Vec<&sioul_core::projects::Route> = project.routes.iter().filter(|r| r.needs_body()).collect();
        if routes.is_empty() {
            return;
        }
        let path = sioul_core::links::LocalLinks::default_path();
        let mut ties = sioul_core::links::LocalLinks::load(&path);
        let before = ties.links.len();
        let gate = porch::Gate::load(&config, sioul_core::zone::now().timestamp().as_second());
        for account in config.accounts.iter().filter(|a| a.syncs()) {
            let files = sioul_core::mailindex::message_files(&account.maildir_path());
            for mid in gate.routed(&routes, files.iter().map(PathBuf::as_path)) {
                ties.add(&sioul_core::links::mail_uri(&mid), &sioul_core::links::project_uri(&project.id), "project");
            }
        }
        if sioul_core::links::LocalLinks::add_all(&path, &ties.links[before..]).unwrap_or(false) {
            show(&qt, &shared);
        }
    });
}

/// A shielded address that allows the AI: what it has not read yet, read now,
/// before the Porch shows it again. Nothing is sent without a key.
fn read_shielded(qt: &QtThread, id: &str) {
    let config = load_config();
    if !config.account(id).is_some_and(|a| a.ai_reads()) {
        return;
    }
    if let Err(e) = sioul_sync::shield_ai::read_new(&config) {
        set_status(qt, e.sentence(tr(), "Anthropic"));
    }
}

/// Learns the provider's authserv-id once per session, while it is unknown.
fn learn(qt: &QtThread, shared: &Shared, id: &str) {
    if shared.learned.lock().map_or(true, |l| l.contains(id)) {
        return;
    }
    let Some(account) = load_config().account(id).cloned() else { return };
    match sioul_sync::learn_provider(&config_path(), &account) {
        Ok(Learned::TooEarly) => {}
        Ok(learned) => {
            if let Ok(mut done) = shared.learned.lock() {
                done.insert(id.to_string());
            }
            match learned {
                Learned::Id(provider) => set_status(qt, say("sync-learned", &[("account", id.to_string()), ("id", provider)])),
                Learned::Nothing => set_status(qt, say("sync-not-learned", &[("account", id.to_string())])),
                _ => {}
            }
        }
        Err(e) => set_status(qt, e),
    }
}

/// One notice per code among new mail (`CodeView::notice`,
/// docs/notifications.md), and one for each code set aside as forged, said
/// without it (`view::set_aside_codes`): to do, until the code expires; Copy
/// (taking it away), Open the message, and a click on it opening its
/// message; taken away too once its message is read or dismissed on any
/// device. As the matrix of what reaches you says: at once at every time,
/// fixed since 24 November 2026; while you sleep, only a proven sender's you
/// deal with already (`view::codes_told`).
/// On a phone, Android's (`code_notices`), from the window's fetches and the
/// background service's alike.
pub(crate) fn notify_codes(hours: &crate::hours::Hours, files: &[PathBuf]) {
    let out = crate::tell::own(hours, sioul_core::attention::Kind::Codes);
    if !out.told {
        return;
    }
    let asleep = crate::hours::attention_now(hours).times.contains(&sioul_core::attention::Column::Sleep);
    if cfg!(target_os = "android") {
        code_notices(files, out.pierce, asleep);
        return;
    }
    let config = load_config();
    let now = sioul_core::zone::now().timestamp().as_second();
    let senders = porch::Senders::load(&config);
    // Codes are decided before projects and screening: neither is needed here.
    let judged = porch::judge(files, &config.mail_sources(), None, &KnownSenders::default(), &senders, now);
    let dealings = asleep.then(sioul_core::spam::vouched::current);
    // A code set aside as forged is said too, never shown; asleep, only a sender's you deal with (`view::codes_told`).
    for code in view::codes_told(&judged, dealings.as_deref().map(|dealings| (&senders, dealings)), tr()) {
        let notice = code.notice(&tr().text("notify-copy", None), &tr().text("notify-open-message", None));
        // Read or dismissed on any device, or read here: settled.
        let told = sioul_core::notices::Told { at: 0, ids: vec![code.notice.id.clone()], items: vec![code.key.clone()] };
        crate::tell::tell_as(hours, notice, out, Some(Box::new(move || crate::notices::settled_mail(&told))));
    }
}

/// The codes a previous run showed, told again from their messages
/// (`tell::start`): those still valid and not settled.
pub(crate) fn retell_codes(hours: &crate::hours::Hours, files: &[PathBuf]) {
    notify_codes(hours, files);
}

/// The codes among new mail on a phone (docs/android.md, "Notifications"):
/// each a notice to do in Android's "To act on" (`eventalarms::code_note`),
/// passing one of Sioul's modes when the matrix lets codes through
/// (`pierce`); Copy, Open the message, a tap opening it; on the lock screen
/// its title alone. Kept here (`notices::posted_code`) until its message is
/// read or dismissed on any device, then taken away
/// (`notices::withdraw_if_settled`); gone by itself once copied or expired.
fn code_notices(files: &[PathBuf], pierce: bool, asleep: bool) {
    let config = load_config();
    let now = sioul_core::zone::now().timestamp().as_second();
    let senders = porch::Senders::load(&config);
    let judged = porch::judge(files, &config.mail_sources(), None, &KnownSenders::default(), &senders, now);
    let dealings = asleep.then(sioul_core::spam::vouched::current);
    for code in view::codes_told(&judged, dealings.as_deref().map(|dealings| (&senders, dealings)), tr()) {
        let notice = code.notice(&tr().text("notify-copy", None), &tr().text("notify-open-message", None));
        if notice.about.is_empty() || !crate::eventalarms::code_note(&notice, pierce) {
            continue;
        }
        crate::notices::posted_code(&notice.about, sioul_core::notices::Told { at: 0, ids: vec![code.notice.id.clone()], items: vec![code.key.clone()] });
    }
}

/// Where attachments are written to be opened: `<cache>/sioul/attachments/<message>/`.
fn attachment_cache(key: &str) -> PathBuf {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    config::cache_dir().join("attachments").join(format!("{:016x}", hasher.finish()))
}

/// Attachments written to be opened, taken out of the cache once a day old,
/// overwritten first: a decrypted one would stay readable there otherwise
/// (docs/client.md, "What a disk keeps"). Looked at every hour while Sioul
/// runs, in the tray too (`keep_forgetting_opened_attachments`), and once
/// as it quits (lib.rs).
pub(crate) fn forget_opened_attachments() {
    let Ok(entries) = crate::files::read_dir(config::cache_dir().join("attachments")) else { return };
    let day = std::time::Duration::from_secs(86_400);
    for entry in entries.filter_map(Result::ok) {
        if entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > day) {
            let _ = sioul_core::filelock::remove_dir_wiping(&entry.path());
        }
    }
}

/// `forget_opened_attachments` now and every hour, in a thread of its own:
/// never on the window's thread, where each file overwritten and flushed
/// would hold its first frame. Once a day, the damaged copies put aside for
/// their days go too (`calls::forget_put_aside`), and what reads as an
/// earlier version of itself is said in the list of problems, sharing or not.
fn keep_forgetting_opened_attachments(issues: sioul_core::issues::Issues) {
    crate::spawn_named("attach-forget", move || {
        for hour in 0u64.. {
            forget_opened_attachments();
            if hour % 24 == 0 {
                sioul_core::calls::forget_put_aside(jiff::Timestamp::now().as_millisecond());
                crate::storesettings::say_behind(&issues);
            }
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    });
}

/// A file come by mail, or offered by a site (`downloads`), marked as the
/// system marks what comes from the Internet: the Mark of the Web on
/// Windows, the quarantine on macOS (through the system's own `xattr`, no
/// library of Sioul's). Office then opens it in Protected View, Gatekeeper
/// checks it. A disk that cannot keep the mark leaves the file as it is.
pub(crate) fn mark_from_outside(file: &Path) {
    #[cfg(windows)]
    {
        let mut stream = file.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = crate::files::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    #[cfg(target_os = "macos")]
    {
        let stamp = format!("0081;{:x};Sioul;", jiff::Timestamp::now().as_second());
        let _ = std::process::Command::new("xattr").args(["-w", "com.apple.quarantine", &stamp]).arg(file).output();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = file;
}

/// The downloads folder the desktop names.
fn downloads() -> PathBuf {
    config::downloads_dir()
}

/// `name`, else "name (2).ext", "name (3).ext"… so nothing is overwritten.
fn free_path(folder: &Path, name: &str) -> PathBuf {
    let wanted = folder.join(name);
    if !wanted.present() {
        return wanted;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem.to_string(), format!(".{ext}")),
        _ => (name.to_string(), String::new()),
    };
    (2..).map(|n| folder.join(format!("{stem} ({n}){extension}"))).find(|p| !p.present()).unwrap_or(wanted)
}

/// An attachment's name as one file in a folder. The core takes any path out
/// of it; Windows also reads "C:x" as a drive, "a:b" as a hidden stream and
/// "CON", "NUL"… as devices: those characters become "_", those names get one
/// in front, and the dots and spaces it would drop at the end go.
fn one_file_name(name: &str) -> String {
    let odd = |c: char| matches!(c, '/' | '\\') || (cfg!(windows) && matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*'));
    let mut name: String = name.chars().map(|c| if odd(c) { '_' } else { c }).collect();
    if cfg!(windows) {
        name = name.trim_end_matches(['.', ' ']).to_string();
        let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        let numbered = stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit();
        if numbered || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
            name.insert(0, '_');
        }
    }
    if matches!(name.as_str(), "" | "." | "..") { "attachment".into() } else { name }
}

/// What happens to an attachment once the antivirus found it clean. One the
/// desktop would run rather than show (`links::is_program`: programs, scripts,
/// shortcuts, installers, disk images) is only saved.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Afterwards {
    Open,
    Save,
    Paper,
}

impl Afterwards {
    fn of(what: i32) -> Afterwards {
        match what {
            1 => Afterwards::Save,
            2 => Afterwards::Paper,
            _ => Afterwards::Open,
        }
    }
}

/// Writes an attachment to the cache, has the antivirus check it, then does
/// what `attachments::decide` says: opens or saves it, asks once when it was
/// not checked (no antivirus found, none answered, too big), or refuses it;
/// the copy goes unless it opens. `unchecked`: you said yes to that question,
/// and it goes without a check, said so. On a phone, which has no antivirus
/// Sioul can call, nothing is scanned and nothing claims it: the attachment
/// opens in the app you choose, or Android asks where to save it
/// (`attachments`).
fn checked_attachment(qt: &QtThread, shared: &Arc<Shared>, key: String, index: i32, afterwards: Afterwards, unchecked: bool) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("backend", move || {
        let world = World::load();
        // Set aside, a message's attachments are not opened.
        let judged = world.judge(&key).filter(|(_, t)| !matches!(t.lane, porch::Lane::SetAside | porch::Lane::Forged));
        let subject = judged.as_ref().map(|(_, t)| sioul_core::subject::shown(&sioul_core::words::current(), &t.card.subject).to_string()).unwrap_or_default();
        let found = judged.and_then(|(path, _)| reading::attachment_from(&crypto::readable(&path)?, u32::try_from(index).ok()?));
        let Some((name, bytes)) = found else {
            set_status(&qt, tr().text("ui-attachments-closed", None));
            return;
        };
        let name = one_file_name(&name);
        let phone = crate::attachments::phone();
        // A program is never started from a mail, checked or not: an antivirus
        // may not know a new one yet. Saved, it is yours to run. On a phone,
        // Android's installers too. Decided before any scan or question.
        if afterwards != Afterwards::Save && crate::attachments::kept_closed(&name, phone) {
            set_status(&qt, say("attachment-program", &[("name", name)]));
            return;
        }
        let folder = attachment_cache(&key);
        let file = folder.join(&name);
        if crate::files::create_dir_all(&folder).and_then(|()| crate::files::write(&file, &bytes)).is_err() {
            set_status(&qt, say("scan-error", &[("name", name), ("detail", folder.display().to_string())]));
            return;
        }
        mark_from_outside(&file);
        if !phone && !unchecked {
            set_status(&qt, say("scan-running", &[("name", name.clone())]));
        }
        // Keyed anew each session: a file cannot be made to pass for one found clean.
        static KEYS: OnceLock<std::collections::hash_map::RandomState> = OnceLock::new();
        let content = std::hash::BuildHasher::hash_one(KEYS.get_or_init(Default::default), &bytes);
        let known_clean = shared.clean.lock().is_ok_and(|c| c.contains(&content));
        use crate::attachments::{Act, Check, Does, Found, System};
        let found = match crate::attachments::check(phone, known_clean, unchecked) {
            Check::Scan => Found::Scanned(antivirus::scan(&file)),
            // Your yes, knowing it was not checked.
            Check::Skip if unchecked => Found::Chosen,
            // The same bytes, found clean earlier in this session.
            Check::Skip => Found::Scanned(Verdict::Clean),
            Check::Unchecked => Found::Phone,
        };
        if found == Found::Scanned(Verdict::Clean)
            && !known_clean
            && let Ok(mut clean) = shared.clean.lock()
        {
            clean.insert(content);
        }
        let system = System::here();
        let presence = if phone { antivirus::Presence::Absent } else { antivirus::presence() };
        let act = match afterwards {
            Afterwards::Open => Act::Open,
            Afterwards::Save => Act::Save,
            Afterwards::Paper => Act::Paper,
        };
        let decision = crate::attachments::decide(&found, system, &presence, act, &name, &antivirus::install_hint());
        // Said after a line of a file saved or kept unchecked.
        let noted = |line: String| if decision.note.is_empty() { line } else { format!("{line} {}", decision.said(decision.note)) };
        let line = match decision.does {
            Does::Go => match afterwards {
                // Android's own app for it, which you choose; the words say it was not checked.
                Afterwards::Open if phone => crate::attachments::open(&file, &name),
                Afterwards::Open => {
                    let url = file_url(&file);
                    let _ = qt.queue(move |sioul| sioul.open_url(QString::from(&url)));
                    decision.said(decision.line)
                }
                Afterwards::Paper => {
                    let kept = crate::papers::keep_checked(&file, &name, &subject);
                    let _ = sioul_core::filelock::remove_wiping(&file);
                    match kept {
                        Ok((path, title, kind)) => {
                            let source = work::uri_of("mail", &key);
                            let _ = qt.queue(move |mut sioul| sioul.as_mut().paper_kept(QString::from(&path), QString::from(&title), QString::from(kind), QString::from(&source)));
                            noted(say("papers-kept", &[("name", name)]))
                        }
                        Err(e) => say("scan-error", &[("name", name), ("detail", e)]),
                    }
                }
                // Android's question where: a phone's downloads are not Sioul's to write.
                Afterwards::Save if phone => crate::attachments::save(&qt, &file, &name),
                Afterwards::Save => {
                    let target = free_path(&downloads(), &name);
                    let saved = crate::files::create_dir_all(downloads()).and_then(|()| crate::files::copy(&file, &target));
                    let _ = sioul_core::filelock::remove_wiping(&file);
                    match saved {
                        Ok(_) => {
                            mark_from_outside(&target);
                            noted(say("ui-saved", &[("path", target.display().to_string())]))
                        }
                        Err(e) => say("scan-error", &[("name", name), ("detail", e.to_string())]),
                    }
                }
            },
            Does::Refuse => {
                let _ = sioul_core::filelock::remove_wiping(&file);
                decision.said(decision.line)
            }
            // Not checked: one question, which says so and that it may be
            // dangerous; on yes, `attachment_unchecked` comes back here.
            Does::Ask => {
                let _ = sioul_core::filelock::remove_wiping(&file);
                let what = match afterwards {
                    Afterwards::Open => 0,
                    Afterwards::Save => 1,
                    Afterwards::Paper => 2,
                };
                let (key, shown, question, action) = (key.clone(), name.clone(), decision.said(decision.question), decision.said(decision.action));
                let _ = qt.queue(move |mut sioul| sioul.as_mut().scan_unavailable(QString::from(&key), index, what, QString::from(&shown), QString::from(&question), QString::from(&action)));
                decision.said(decision.line)
            }
        };
        set_status(&qt, line);
    });
}

/// The settings found, as the form shows them.
#[derive(serde::Serialize)]
struct FoundView {
    host: String,
    port: u16,
    security: &'static str,
    login: String,
    /// "Found: …, from your provider's own settings."
    by: String,
    /// Gmail's app password or Yahoo's, or the general advice.
    hint: String,
    /// Where to make an app password, when the provider is known for wanting one.
    help_url: Option<&'static str>,
    /// Google keeps this address's mail (Gmail, Google Workspace): never its
    /// account password there, an app password or Google's own sign-in.
    google: bool,
    /// A Google key of your own is kept on this device for this address.
    google_key: bool,
    /// Google keeps this address's mail and it is not Gmail's own: a
    /// Google Workspace address, which Google may offer no app password.
    workspace: bool,
    /// Nothing was found: the form opens empty, for the server's name to be typed.
    unfound: bool,
    /// Microsoft keeps this address's mail (Outlook.com, Microsoft 365):
    /// never a password there, Microsoft's own sign-in.
    microsoft: bool,
    /// "personal", "work" or "unknown", as discovery found it.
    microsoft_kind: &'static str,
    /// An application of your own is kept on this device for this address.
    microsoft_key: bool,
    /// What the organisation's administrator does, for the application kept
    /// here or Sioul's (read here, off the window's thread: the keyring).
    microsoft_admin: String,
}

/// A message laid out for reading (`message_json`), with its sender's
/// contact found here (`sender_contact`: its file, "" when none; `sender_several`:
/// several people's cards hold the address, none opens by itself), off the
/// window's thread: finding it reads every address book, which the window's
/// thread did for each message opened (8 December 2026).
fn with_sender_contact(reading: String) -> String {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&reading) else { return reading };
    let address = value.get("from_address").and_then(|a| a.as_str()).unwrap_or_default().to_string();
    let name = value.get("from_name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
    let (contact, several) = if address.is_empty() { (String::new(), false) } else { crate::sendercard::of_email(&address, &name) };
    match value.as_object_mut() {
        Some(fields) => {
            fields.insert("sender_contact".into(), serde_json::Value::String(contact));
            fields.insert("sender_several".into(), serde_json::Value::Bool(several));
            value.to_string()
        }
        None => reading,
    }
}

/// The pictures of the network at `remote` brought (`mailpictures`), and the
/// message read again with them, said as `message_read` says a message read:
/// its text is the same, its pictures come in. Off the window's thread.
fn pictures_brought(qt: &QtThread, shared: &Arc<Shared>, key: String, invitation: String, remote: &[String]) {
    let fetched = sioul_sync::mailpictures::fetch(remote);
    let reading = std::panic::catch_unwind(|| with_sender_contact(message_json(&key, fetched))).unwrap_or_default();
    if reading.is_empty() {
        return;
    }
    let reading = crate::faces::with_face(&reading, shared);
    let _ = qt.queue(move |mut sioul| sioul.as_mut().message_read(QString::from(&key), QString::from(&reading), QString::from(&invitation)));
}

/// A message laid out for reading, as JSON (`view::MessageView`); empty if it
/// cannot be read. Read on a thread of its own (`read_message`), with the
/// pictures of the network brought for it (`fetched`, by address).
fn message_json(key: &str, fetched: HashMap<String, Vec<u8>>) -> String {
    message_view(key, fetched).map_or_else(String::new, |m| json(&m))
}

/// The pictures of the network a message read shows and none brought yet,
/// and whether they come without asking (`view::MessageView::images_auto`).
fn remote_pictures(shown: &view::MessageView) -> (Vec<String>, bool) {
    let remote = shown.html.as_ref().map(|h| h.remote.clone()).unwrap_or_default();
    (remote, shown.images_auto)
}

/// `message_json`, before it is JSON.
/// The start of a message's text for its row's tooltip (MailPage.qml): read
/// from its file kept here, as plain text (`reading::start_of`); never asked
/// of its server, nothing decrypted, nothing fetched. A hostile message's
/// words stay its own: nothing, whatever the window asks (review S5).
fn message_start(key: &str) -> String {
    let not_here = || tr().text("mail-start-not-here", None);
    let Some((_, file)) = mail::locate(key) else { return not_here() };
    if World::load().judge(key).is_none_or(|(_, triaged)| triaged.lane == sioul_core::porch::Lane::Hostile) {
        return String::new();
    }
    let Ok(raw) = crate::files::read(&file) else { return not_here() };
    match sioul_core::reading::start_of(&raw) {
        sioul_core::reading::Start::Words(words) => words,
        sioul_core::reading::Start::Encrypted => tr().text("mail-start-encrypted", None),
        sioul_core::reading::Start::Nothing => tr().text("mail-start-nothing", None),
    }
}

fn message_view(key: &str, fetched: HashMap<String, Vec<u8>>) -> Option<view::MessageView> {
    let world = World::load();
    let own = mail::own_addresses(&world.config);
    let shown = world.judge(key).and_then(|(path, triaged)| {
        let raw = crate::files::read(&path).ok()?;
        crypto::learn_autocrypt(&raw, &triaged);
        let (opened, protection) = match crypto::open(&raw) {
            Some((opened, protection)) => {
                crypto::learn_certificates(&raw, &protection, &triaged);
                (opened, Some(protection))
            }
            None => (None, None),
        };
        // Opened from its encryption: its pictures never come on their own, which would
        // tell its sender that the encrypted message was read (review N3).
        let decrypted = opened.is_some() && protection.as_ref().is_some_and(|p| p.encrypted);
        let mut shown = view::message_from(opened.as_deref().unwrap_or(&raw), &path, &triaged, &own, tr(), protection, Some(fetched))?;
        let located = mail::locate(key);
        shown.role = located.as_ref().and_then(|(account, file)| sioul_sync::mailbox::folder_of(account, file)).map(|f| f.role);
        // Pictures of the network (docs/client.md, "Pictures"): as Mail's settings say; without
        // asking only for mail that may be trusted with it, never from the junk or the trash.
        shown.images = world.config.mail.images();
        shown.images_trusted = shown.images_trusted && !matches!(shown.role, Some(sioul_core::folders::Role::Junk | sioul_core::folders::Role::Trash | sioul_core::folders::Role::Forged));
        shown.images_sender = shown.images_sender && shown.images_trusted && shown.sender_judgeable && !shown.from_address.is_empty();
        // Without a click only over the networks Mail's settings allow pictures on
        // (`[mail] pictures_network`, as the faces); "Load them" still brings them.
        shown.images_auto = shown.images_trusted
            && !decrypted
            && (shown.images == "always" || (shown.images == "ask" && shown.images_sender && world.config.mail.images_always_from(&shown.from_address)))
            && crate::faces::network_allows(&world.config);
        shown.unsubscribe = mail::unsubscribe_view(&world.config, &world.senders, &triaged);
        // Forged: its banner, who it claims to be and where it comes from (docs/porch.md, "Forged mail").
        let in_folder = shown.role == Some(sioul_core::folders::Role::Forged);
        shown.forged = view::forged_view(&triaged, &sioul_core::words::Words::of(&world.config), in_folder, tr());
        // Legitimate, usurped or spam: the card's one control, with its account's folder for
        // usurped mail, or what the first-time question offers (docs/porch.md, "Spam, usurped or legitimate").
        shown.standing = standing_view(&triaged, shown.role, located.as_ref().map(|(account, _)| account));
        // Which of the person's addresses received it, for the full head (whoever it was written to).
        shown.received_at = located.as_ref().and_then(|(account, _)| account.address.clone()).unwrap_or_default();
        // Sent and not delivered: the delivery report tied to it, which the mark opens (`view::undelivered`).
        if !shown.uri.is_empty() {
            shown.undelivered = view::undelivered(&sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path())).remove(&shown.uri).unwrap_or_default();
        }
        Some(shown)
    });
    shown
}

/// The message at `key` read, off the window's thread, and said to the
/// window (`message_read`): when it opens, and again once something its card
/// shows changed (its account's folder for usurped mail chosen).
pub(crate) fn read_now(qt: &QtThread, shared: &Arc<Shared>, key: String) {
    // A message that makes the reading fail is one that cannot be read: the pane says so, never waits.
    let view = std::panic::catch_unwind(|| message_view(&key, HashMap::new())).unwrap_or_default();
    let (remote, auto) = view.as_ref().map(remote_pictures).unwrap_or_default();
    let reading = with_sender_contact(view.map_or_else(String::new, |m| json(&m)));
    // Its sender's picture, as the list's row found it (nothing asked of the web here).
    let reading = crate::faces::with_face(&reading, shared);
    let invitation = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pim::invitation(shared, &key))).unwrap_or_default();
    let said = (key.clone(), invitation.clone());
    let _ = qt.queue(move |mut sioul| sioul.as_mut().message_read(QString::from(&key), QString::from(&reading), QString::from(&invitation)));
    // Its pictures of the network, when they come without asking: the text first, then them.
    if auto && !remote.is_empty() {
        pictures_brought(qt, shared, said.0, said.1, &remote);
    }
}

/// The card's control of a message (`view::standing_view`): your newest word
/// on it, its folder's purpose and its lane, with its account's folder for
/// usurped mail, the folders that could hold it and the name offered.
fn standing_view(triaged: &sioul_core::porch::Triaged, role: Option<sioul_core::folders::Role>, account: Option<&sioul_core::config::Account>) -> view::StandingView {
    let word = sioul_core::spam::labels::said_word(&triaged.card);
    let folder = account.and_then(|a| a.forged_folder.clone()).filter(|f| !f.trim().is_empty()).unwrap_or_default();
    let mut standing = view::standing_view(word, role, &triaged.lane, &folder, tr());
    if let Some(account) = account {
        let listed = sioul_sync::mailbox::folders(&account.id);
        standing.account = account.id.clone();
        standing.choices = listed.iter().filter(|f| sioul_core::forged::refused(&listed, &f.name).is_none()).map(|f| (f.name.clone(), f.display.clone())).collect();
        standing.suggested = sioul_core::forged::suggested(tr());
    }
    standing
}

impl qobject::Sioul {
    pub(crate) fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.rust().shared.0)
    }

    /// A Porch's or a mailbox's act, made by the mail acts' own worker (`Shared::mail_acts`),
    /// after every act pressed before it, never on the window's thread (I/O audit #8: each
    /// found its message's file, read the settings, renamed it and wrote the journal there).
    /// What it says goes to the status line, as before.
    fn mail_act(&self, act: impl FnOnce(&QtThread, &Arc<Shared>) + Send + 'static) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let queue = shared.mail_acts.clone();
        queue.put("mail-acts", Box::new(move || act(&qt, &shared)));
    }

    fn text(&self, id: &QString) -> QString {
        QString::from(&tr().text(&id.to_string(), None))
    }

    fn manual_section(&self, address: &QString) -> QString {
        QString::from(&crate::manual::section(&address.to_string()))
    }

    fn manual_find(&self, words: &QString) -> QString {
        let words = words.to_string();
        QString::from(&if words.trim().is_empty() { crate::manual::contents() } else { crate::manual::found(&words) })
    }

    fn text_args(&self, id: &QString, args: &QString) -> QString {
        let given: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&args.to_string()).unwrap_or_default();
        let pairs: Vec<(&str, String)> = given.iter().map(|(k, v)| (k.as_str(), v.as_str().map_or_else(|| v.to_string(), str::to_string))).collect();
        QString::from(&say(&id.to_string(), &pairs))
    }

    fn text_with(&self, id: &QString, name: &QString, value: &QString) -> QString {
        QString::from(&say(&id.to_string(), &[(&name.to_string(), value.to_string())]))
    }

    fn text_counted(&self, id: &QString, n: i32) -> QString {
        QString::from(&tr().text(&id.to_string(), Some(&tr().counted(usize::try_from(n).unwrap_or(0)))))
    }

    fn start(mut self: Pin<&mut Self>) {
        let began = std::time::Instant::now();
        // Each kind of object said changed by the one place that writes it: the views hear it (changes.rs).
        crate::changes::listen(&self.qt_thread(), &self.shared());
        // What a phone shows only once its files are sealed, the sealing gone on with.
        let qt = self.qt_thread();
        crate::phonestore::when_sealed(move || features_now(&qt));
        // What another program changes (the command line, the agents' tools), by its stamps; what an
        // AI agent changes through `sioul mcp`, said with Undo when its journal's stamp moves (agents.rs).
        crate::changes::watch(&self.qt_thread(), &self.shared());
        // Each agenda's role given its person, those typed before Sioul did (docs/persons.md).
        crate::spawn_named("backend", crate::persons::tie_roles);
        // Said once, at this start: plain files written beside what Sioul keeps (an older Sioul, another
        // program, a backup put back by hand), set aside and never read as current, and where; `sioul store
        // bring-in` takes one in (docs/store.md, "The move").
        let set_aside = crate::SET_ASIDE.swap(0, std::sync::atomic::Ordering::Relaxed);
        if set_aside > 0 {
            let folder = crate::ASIDE_FOLDER.lock().map(|mut f| std::mem::take(&mut *f)).unwrap_or_default();
            let mut args = tr().counted(set_aside);
            args.set("folder", folder);
            tell(&self.qt_thread(), &self.shared(), tr().text("store-set-aside", Some(&args)));
        }
        // Said once: files the sealing left in clear where they are (or the sealing stopped); the next start tries again.
        match crate::LEFT_PLAIN.swap(0, std::sync::atomic::Ordering::Relaxed) {
            0 => {}
            usize::MAX => tell(&self.qt_thread(), &self.shared(), tr().text("store-gate-move-stopped", None)),
            left => tell(&self.qt_thread(), &self.shared(), tr().text("store-left-plain", Some(&tr().counted(left)))),
        }
        // Said once on this device: what Sioul keeps here could not be sealed (the keyring refused the
        // store's key), with why and what to do; nothing lost, each start tries again (docs/store.md, "The move").
        let not_sealed = crate::NOT_SEALED.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default();
        if !not_sealed.is_empty() && crate::eventplace::first_time("store-not-sealed") {
            tell(&self.qt_thread(), &self.shared(), say("store-not-sealed", &[("why", not_sealed)]));
        }
        // Said once on this device after the update: what no longer reminds you (review of 3346ff96, 6).
        {
            let qt = self.qt_thread();
            crate::spawn_named("backend", move || crate::remind::tell_once_since_whose(&qt));
        }
        // A timer left running (an update, a restart) shown at once in the focus window and its
        // notification, never only at the first plan or the minute's turn (15am).
        {
            let (qt, shared) = (self.qt_thread(), self.shared());
            crate::spawn_named("time-note", move || crate::work::focus_said(&qt, &shared));
        }
        // Nothing ends when a window starts or closes (decision 10): each state has its own end.
        // The configuration's migrations run first on a thread of their own, the views' jobs
        // started at their end (below, `migrate_at_start`).
        // The invitations Sioul sends itself, and its servers' word on those they send (outbox.rs).
        crate::outbox::start(&self.qt_thread(), &self.shared());
        // Emoji follow Settings ▸ Display from before the window's first text (lib.rs, `run`).
        let reading = reading_json();
        self.as_mut().set_reading(QString::from(&reading));
        notes_folder_now(&self.qt_thread(), &self.shared());
        storage_move_now(&self.shared().hours, &self.qt_thread());
        self.as_mut().set_device_kind(QString::from(crate::devicekind::kind().word()));
        // Said again now that Android's side answers (a first sentence may have come before it).
        crate::devicekind::name_in_words();
        self.as_mut().set_telephony(crate::devicekind::telephony());
        let keyboard = crate::devicekind::keyboard_now(&self.qt_thread());
        self.as_mut().set_keyboard(keyboard);
        // The tags' looks, read off the window's thread and shown when read (io-threads audit #6).
        {
            let qt = self.qt_thread();
            crate::spawn_named("backend", move || {
                let looks = tag_looks_json();
                let _ = qt.queue(move |mut sioul| sioul.as_mut().set_tag_looks(QString::from(&looks)));
            });
        }
        // What now is for, made off the window's thread and shown when made (`nowkept`).
        crate::nowkept::ask(&self.qt_thread(), &self.shared());
        // A phone's site screen asks the window's vault for a login (sitefill.rs): a request
        // that waited for the window while Android had ended Sioul is told now.
        crate::sitefill::started(&self.qt_thread(), &self.shared());
        // What other applications handed (a share, a mailto: link), made drafts (docs/client.md).
        crate::outside::started(self.as_mut());
        // The pauses' do-not-disturb as they are, a "Pause" pressed on a phone's tile (docs/pauses.md).
        crate::pauses::tick(&self.qt_thread(), &self.shared());
        // Your sites' own icons, from the start rather than at the first minute.
        crate::sites::favicon_tick(&self.qt_thread());
        update_weather(&self.qt_thread(), &self.shared());
        // The task pages as you left them are read already, with the window's object (`WindowShared`).
        let (qt, shared) = (self.qt_thread(), self.shared());
        // The Porch, its overlaps and the tasks' lists as this device last showed them, with the
        // first frame, until the fresh ones below replace them in place (lastview.rs).
        let early = shared.last_view_early.lock().ok().and_then(|mut early| early.take());
        // On a phone, the last view shown, the views' jobs begin with the first frame (`start_jobs`):
        // started now, they took the phone's few cores from the window drawing it (15 December 2026: a
        // first frame at 1,551 ms against 983 ms while the kept reading's copy was read beside it).
        let after_frame = crate::lastview::show_at_start(self.as_mut(), &qt, early) && cfg!(target_os = "android");
        {
            // The configuration's migrations (each a read, a decryption and a parse of the whole
            // file, two under its exclusive lock) were made here, on the window's thread, before
            // the first frame at every start: now on a thread of their
            // own, the views' jobs started at their end, so that none reads the configuration before.
            let (later, held) = (qt.clone(), Arc::clone(&shared));
            crate::spawn_named("backend", move || {
                // The settings the last run could not write before it ended: asked again, in order,
                // once the migrations ran. Over a configuration changed since (a newer value come from
                // another device), only a list's change is; the rest is dropped and said (review 11
                // R11-4). Taken before the migrations, which never count as a change come since; while
                // the settings are shared, a plain value is said, never written: another device's newer
                // one may not have arrived yet (review 12 R12-1).
                let (settings_shared, drafts_shared) = (crate::share::shares_part("settings"), crate::share::shares_part("drafts"));
                let taken = crate::settingswriter::take_kept(&settings_kept_path(), &config_path(), settings_shared, kept_locally);
                migrate_at_start();
                // The window's features read (docs/features.md); no key written at a start (review 16
                // R16-4: it could undo a switch made on another device before they exchanged).
                features_now(&later);
                // The kept file stays until they are written (review 12 R12-10).
                held.settings_writer.ask_again(taken.again, &setting_work(&later, &held), &settings_kept_path(), &config_path());
                let settings_dropped = (!taken.dropped.is_empty()).then(|| settings_dropped_line(&taken.dropped));
                // The drafts' last saves the last run could not write: asked again over the same
                // draft; a draft changed since (another device, sent) is left as it is, said.
                let (again, changed, unfinished) = crate::draftswriter::take_saves(&drafts_kept_path(), draft_stamp, drafts_shared);
                held.drafts_writer.ask_again(again, &draft_work(&later, &held), &drafts_kept_path());
                // A Send, a file attached or taken off, a deletion left waiting: never done now, said
                // (review 12 R12-4); all of it in one line, each draft named (review 13 R13-2: one
                // line each wrote over the one before, and a Send could go unsaid).
                let line = kept_line(settings_dropped, &changed, &unfinished, draft_subject);
                if !line.is_empty() {
                    tell(&later, &held, line);
                }
                // Whose stocks, for the Supplies page before the first re-plan (review-2 N2).
                crate::supplies::know_stocks(&held);
                if after_frame {
                    std::thread::sleep(JOBS_AFTER_FRAME_AT_MOST);
                }
                start_jobs(&later, &held);
            });
        }
        // The tasks' changes the last run closed or was stopped before writing: sent now.
        crate::taskwrites::resume(&qt, &shared);
        start_watchers(&qt, &shared);
        // The notices' presses heard, the previous run's taken away (tell.rs, docs/notifications.md).
        crate::tell::start(&self.shared().hours, &qt);
        // Your people's line, said once (review M2): read from the persons' file, never the window's
        // state; not while pictures are taken, which tell nothing.
        if std::env::var_os("SIOUL_GRAB").is_none() {
            let hours_kept = self.shared().hours.clone();
            crate::spawn_named("backend", move || crate::reaches::tell_circle_once(&hours_kept));
        }
        // On a phone, a notification tapped while Sioul was not running opens
        // its thing once the window is up (`take_taps`: Qt may start Active,
        // and `back_here` never come); the notices to know posted meanwhile
        // start their minutes now, the phone in use.
        if cfg!(target_os = "android") {
            let _ = qt.queue(|sioul| sioul.take_taps());
            crate::spawn_named("backend", crate::eventalarms::seen);
        }
        // Taking pictures of your own pages syncs nothing; the test build does, for its scripted runs.
        if std::env::var_os("SIOUL_GRAB").is_none() || cfg!(feature = "insecure-test-tls") {
            pim::start_dav_watchers(&qt, &shared);
        }
        // Which antivirus the system says it has (Windows' Security Center), asked
        // once off the window's thread, for the words above the attachments.
        if !crate::attachments::phone() {
            crate::spawn_named("backend", antivirus::presence);
        }
        // Sioul's own antivirus signatures, when the system has none: kept current once a day.
        if !offline() {
            crate::spawn_named("backend", || {
                let _ = antivirus::refresh_signatures();
            });
        }
        // Attachments opened a day ago or more (decrypted ones too) leave the cache, every hour.
        keep_forgetting_opened_attachments(self.shared().issues.clone());
        // Reminders with the window closed: their watcher started again if it ended (remind.rs).
        crate::remind::keep_watching();
        // The languages your mail is written in: decided once, a new one offered (languages.rs).
        crate::languages::start(&self.shared().hours, &qt);
        // The maps' tiles through this device's own relay, started off the window's thread (map.rs).
        crate::map::start_relay(&qt, &shared);
        // What the start held the window's thread for, before its first frame (docs/building.md, "Timing lines").
        eprintln!("sioul-perf: start: {} ms on the window's thread", began.elapsed().as_millis());
        // Mail fetched before Sioul checked senders itself is checked once,
        // quietly; the checks ask DNS, so not in a demo.
        if offline() {
            return;
        }
        let (qt, shared) = (qt.clone(), Arc::clone(&shared));
        crate::spawn_named("backend", move || {
            let config = load_config();
            // Stamps an earlier Sioul wrote long after the message arrived, softened once
            // (16 December 2026; `mail::soften_late`): before any new check reads them.
            let softened = crate::mail::soften_late(&config);
            let mut checked = 0;
            for source in config.mail_sources() {
                let written = sioul_sync::verify::verify_folder(&source.folder, false);
                // Its index reads them again, with their checks (`mailcache::forget`).
                if let Some(account) = source.account.as_deref() {
                    let uniques: Vec<String> = written.iter().filter_map(|p| p.file_name()).map(|n| sioul_core::maildir::unique_part(&n.to_string_lossy()).to_string()).collect();
                    sioul_core::mailcache::forget(account, "", &uniques);
                }
                checked += written.len();
            }
            // Mail stored before Sioul knew your provider's subject tags, checked again once
            // on this device (part 2 of 4 November 2026; `mail::recheck_tagged`).
            let rewritten = crate::mail::recheck_tagged(&qt, &shared, &config);
            if softened + checked + rewritten > 0 {
                show(&qt, &shared);
            }
        });
    }

    fn refresh(self: Pin<&mut Self>) {
        show(&self.qt_thread(), &self.shared());
    }

    /// Everything again: what is on this device (notes, tasks, the plan, the
    /// weather) read at once; everything of every server asked, both ways, on a
    /// thread of its own (`refresh::everything`), the button turning meanwhile.
    fn sync_now(mut self: Pin<&mut Self>) {
        // One at a time: a key held down asks no server twice.
        if *self.busy() {
            return;
        }
        let (qt, shared) = (self.qt_thread(), self.shared());
        show(&qt, &shared);
        pim::show_pim(&qt, &shared);
        work::show_work(&qt, &shared);
        update_weather(&qt, &shared);
        // Each account's next report is the person's answer (`SyncAsked`), asked before any starts.
        if let Ok(mut asked) = shared.sync_asked.lock() {
            asked.ask(jiff::Timestamp::now().as_second());
        }
        self.as_mut().set_busy(true);
        self.as_mut().set_status(QString::from(&tr().text("ui-refreshing", None)));
        // Off the window's thread: it reads the extensions' state, and waits for every answer.
        crate::spawn_named("refresh", move || crate::refresh::everything(&qt, &shared));
    }

    fn open_anyway(self: Pin<&mut Self>) {
        let shared = self.shared();
        shared.opened_anyway.store(true, Ordering::Relaxed);
        show(&self.qt_thread(), &shared);
    }

    fn done(self: Pin<&mut Self>) {
        let shared = self.shared();
        // What the Porch shows now, closed as it is now (memory); the state's file on the acts' worker.
        let newest = shared.shown.lock().map(|s| s.clone()).unwrap_or_default();
        shared.opened_anyway.store(false, Ordering::Relaxed);
        self.mail_act(move |qt, shared| {
            let path = PorchState::default_path();
            let mut state = PorchState::load(&path);
            state.close(&newest);
            let line = state_saved(&path, state.save(&path), tr().text(if newest.is_empty() { "done-nothing" } else { "done-closed" }, None));
            set_status(qt, line);
            show(qt, shared);
        });
    }

    fn read_message(self: Pin<&mut Self>, key: &QString) {
        let (qt, key, shared) = (self.qt_thread(), key.to_string(), self.shared());
        crate::spawn_named("backend", move || read_now(&qt, &shared, key));
    }

    fn load_images(self: Pin<&mut Self>, key: &QString, always: bool) {
        let (qt, key, shared) = (self.qt_thread(), key.to_string(), self.shared());
        crate::spawn_named("backend", move || {
            let Some(view) = std::panic::catch_unwind(|| message_view(&key, HashMap::new())).ok().flatten() else { return };
            // "Never" brings none, whoever asks.
            if view.images == "never" {
                return;
            }
            // "Always for this sender": kept for a proven sender of a message that may be trusted with it.
            if always && view.images_sender {
                let config = World::load().config;
                if !config.mail.images_always_from(&view.from_address) {
                    // Set over the list as read: a sender another device added meanwhile stays.
                    let before = config::SettingValue::Texts(config.mail.images_from.clone());
                    let mut senders = config.mail.images_from.clone();
                    senders.push(view.from_address.to_ascii_lowercase());
                    if let Err(e) = sioul_core::settings::change(&config_path(), "mail.images_from", Some(&before), &config::SettingValue::Texts(senders)) {
                        eprintln!("{e}");
                    }
                }
            }
            let (remote, _) = remote_pictures(&view);
            let invitation = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pim::invitation(&shared, &key))).unwrap_or_default();
            pictures_brought(&qt, &shared, key, invitation, &remote);
        });
    }

    fn find_message(self: Pin<&mut Self>, ticket: i32, asked: &QString) {
        let (qt, asked) = (self.qt_thread(), asked.to_string());
        crate::spawn_named("backend", move || {
            let tell = |answer: &crate::openmail::Answer| {
                let text = json(answer);
                let _ = qt.queue(move |mut sioul| sioul.as_mut().message_found(ticket, QString::from(&text)));
            };
            let asked: crate::openmail::Asked = serde_json::from_str(&asked).unwrap_or_default();
            let asking = crate::openmail::Answer::only("asking");
            // A message that makes the finding fail is one that does not open here: the reader says so, never waits.
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::openmail::find(&asked, &sioul_sync::search::OnServers, &|| tell(&asking))))
                .unwrap_or(crate::openmail::Answer::only("not-here"));
            tell(&answer);
        });
    }

    fn open_attachment(mut self: Pin<&mut Self>, key: &QString, index: i32) {
        if !crate::attachments::phone() {
            self.as_mut().set_status(QString::from(&tr().text("scan-running-any", None)));
        }
        checked_attachment(&self.qt_thread(), &self.shared(), key.to_string(), index, Afterwards::Open, false);
    }

    fn save_attachment(mut self: Pin<&mut Self>, key: &QString, index: i32) {
        if !crate::attachments::phone() {
            self.as_mut().set_status(QString::from(&tr().text("scan-running-any", None)));
        }
        checked_attachment(&self.qt_thread(), &self.shared(), key.to_string(), index, Afterwards::Save, false);
    }

    fn attachments_unscanned(&self) -> bool {
        crate::attachments::phone()
    }

    fn attachments_scan_words(&self) -> QString {
        let system = crate::attachments::System::here();
        // Said at once: Windows' Security Center is asked off this thread (`presence_now`).
        let presence = if system == crate::attachments::System::Phone { antivirus::Presence::Absent } else { antivirus::presence_now() };
        QString::from(&crate::attachments::label(system, &presence))
    }

    fn attachment_unchecked(self: Pin<&mut Self>, key: &QString, index: i32, what: i32) {
        checked_attachment(&self.qt_thread(), &self.shared(), key.to_string(), index, Afterwards::of(what), true);
    }

    fn keep_attachment_as_paper(mut self: Pin<&mut Self>, key: &QString, index: i32) {
        if !crate::attachments::phone() {
            self.as_mut().set_status(QString::from(&tr().text("scan-running-any", None)));
        }
        checked_attachment(&self.qt_thread(), &self.shared(), key.to_string(), index, Afterwards::Paper, false);
    }

    fn papers(&self) -> QString {
        QString::from(&crate::papers::view(&crate::mail::hidden_later(&self.shared())))
    }

    fn bookmarks_call(&self, action: &QString, args: &QString) -> i32 {
        let (action, args) = (action.to_string(), args.to_string());
        // The list leaves out a bookmark whose removal waits for its Undo's seconds (in memory).
        let args = if action == "page" { crate::bookmarks::args_hiding(&args, &crate::mail::hidden_later(&self.shared())) } else { args };
        crate::bookmarks::call(&self.qt_thread(), &self.shared(), &action, &args)
    }

    fn capture_hold(&self) -> QString {
        QString::from(&crate::bookmarks::hold())
    }

    fn capture_navigation_refused(&self, start: &QString, address: &QString) -> QString {
        QString::from(crate::bookmarks::navigation_refused(&start.to_string(), &address.to_string()))
    }

    fn supplies_page(&self) -> QString {
        QString::from(&crate::supplies::page(&self.shared()))
    }

    fn supply_act(&self, token: &QString, act: &QString, json: &QString) {
        let (qt, shared, token, act, json) = (self.qt_thread(), self.shared(), token.to_string(), act.to_string(), json.to_string());
        let queue = shared.form_writes.clone();
        queue.put(
            "formwrites",
            Box::new(move || {
                // An act that breaks is still answered, so that its button never waits for good.
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::supplies::act(&qt, &shared, &act, &json)))
                    .unwrap_or_else(|_| serde_json::json!({ "kind": "supply", "act": act, "id": "", "problem": tr().text("task-save-failed-unknown", None) }).to_string());
                let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn supply_fields(&self) -> QString {
        QString::from(&crate::supplies::fields())
    }

    fn supply_codes_said(&self, codes: &QString) -> QString {
        QString::from(&crate::supplies::codes_said(&codes.to_string()))
    }

    fn supply_look_up(self: Pin<&mut Self>, ean: &QString) {
        crate::supplies::look_up(&self.qt_thread(), &ean.to_string());
    }

    fn task_supplies(&self, uid: &QString) -> QString {
        QString::from(&crate::supplies::task_supplies(&self.shared(), &uid.to_string()))
    }

    fn set_supplies_used(self: Pin<&mut Self>, uid: &QString, uses: &QString) -> QString {
        QString::from(&crate::supplies::set_used(&self.qt_thread(), &self.shared(), &uid.to_string(), &uses.to_string()))
    }

    fn supply_arrived(self: Pin<&mut Self>, uid: &QString, quantity: &QString) -> QString {
        QString::from(&crate::supplies::arrived(&self.qt_thread(), &self.shared(), &uid.to_string(), &quantity.to_string()))
    }

    fn route_models(&self, project: &QString) -> QString {
        QString::from(&crate::routetasks::models(&project.to_string()))
    }

    fn household(&self) -> QString {
        QString::from(&crate::persons::household(&crate::mail::hidden_later(&self.shared())))
    }

    fn persons_made_said(&self) {
        // Its file taken out by the forms' thread, never the window's (review 63 R63-10).
        self.shared().form_writes.put("formwrites", Box::new(crate::persons::made_said));
    }

    fn set_person_agents(self: Pin<&mut Self>, id: &QString, on: bool) -> QString {
        QString::from(&crate::persons::set_agents(&id.to_string(), on))
    }

    fn set_person_agents_health(self: Pin<&mut Self>, id: &QString, on: bool) -> QString {
        QString::from(&crate::persons::set_agents_health(&id.to_string(), on))
    }

    fn say_place(&self, place: &QString) {
        crate::here::say(&self.qt_thread(), &self.shared(), place.to_string());
    }

    fn person_act(&self, token: &QString, act: &QString, json: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        // An agenda's person written: its name shows everywhere again, as an agenda's field
        // written (`set_agenda_field`; the window's `set_agenda_person` did it, review 63 R63-10).
        // So are the places Now and the plan compare, once recognised otherwise.
        let agenda = act.to_string() == "agenda-person" || act.to_string().starts_with("place-");
        // The persons' store written: the household and the pages read it again (`persons_changed`,
        // as a field written on the card says it), then the asker is told.
        // Said only when the act wrote: a refusal leaves the pages as they are, its words with
        // them (review 63 R63-3; the store's own write says the persons changed too).
        let tell: crate::persons::Tell = Arc::new(move |token: String, answer: String| {
            let written = serde_json::from_str::<serde_json::Value>(&answer).ok().is_some_and(|a| a["problem"].as_str().is_none_or(str::is_empty));
            if written && agenda {
                pim::show_pim(&qt, &shared);
                work::show_work(&qt, &shared);
            }
            let _ = qt.queue(move |mut sioul| {
                if written {
                    sioul.as_mut().persons_changed();
                }
                sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer));
            });
        });
        // « This is not a person »'s « Annuler » (review 62 R62-9), in the status line: the files
        // as they were put back by the forms' thread, never the window's, while each is still as
        // the act left it; the persons, the ties and the agendas read again.
        let (qt, shared) = (self.qt_thread(), self.shared());
        let offer: crate::persons::Offer = Arc::new(move |line: String, files: Vec<sioul_core::agentwrites::FileChange>| {
            let said = sioul_core::agentwrites::Said { at: sioul_core::zone::now().timestamp().as_millisecond(), line: line.clone(), files };
            crate::mail::offer_back(&qt, &shared, line, move |qt, shared| {
                let (said, qt) = (said.clone(), qt.clone());
                shared.form_writes.put(
                    "formwrites",
                    Box::new(move || {
                        if !said.put_back() {
                            set_status(&qt, tr().text("person-undo-changed", None));
                        }
                        for kind in [sioul_core::changes::Kind::Persons, sioul_core::changes::Kind::Links, sioul_core::changes::Kind::Agendas] {
                            sioul_core::changes::said(kind);
                        }
                        let _ = qt.queue(|mut sioul| sioul.as_mut().persons_changed());
                    }),
                );
                String::new()
            });
        });
        crate::persons::act_off(&self.shared().form_writes, token.to_string(), act.to_string(), json.to_string(), tell, offer);
    }

    fn set_site_for(self: Pin<&mut Self>, site: &QString, person: &QString) -> QString {
        QString::from(&crate::persons::set_site_for(&site.to_string(), &person.to_string()))
    }

    fn site_person(&self, site: &QString) -> QString {
        QString::from(&crate::persons::site_person(&site.to_string()))
    }

    fn let_in(mut self: Pin<&mut Self>, address: &QString) {
        let address = address.to_string();
        let line = match KnownSenders::let_in(&load_config().known_senders_path(), &address) {
            Ok(()) => {
                // What the screener held of theirs this week meets your rules now.
                crate::arrivals::let_in(&self.qt_thread(), &self.shared(), &address);
                say("ui-let-in-done", &[("address", address)])
            }
            Err(e) => e,
        };
        self.as_mut().set_status(QString::from(&line));
        show(&self.qt_thread(), &self.shared());
    }

    fn block(self: Pin<&mut Self>, entry: &QString) {
        self.set_standing(entry, &QString::from("blocked"));
    }

    fn block_from(self: Pin<&mut Self>, entry: &QString, key: &QString) {
        let (key, entry) = (key.to_string(), entry.to_string().trim().to_ascii_lowercase());
        self.mail_act(move |qt, shared| {
            crate::mail::label_blocked(&key);
            standing_said(qt, shared, crate::senders::set_standing_of(&serde_json::json!([entry]).to_string(), "blocked"));
        });
    }

    fn unblock(self: Pin<&mut Self>, entry: &QString) {
        let entry = entry.to_string();
        self.mail_act(move |qt, shared| {
            let line = crate::senders::unblock(&entry);
            set_status(qt, line);
            show(qt, shared);
            pim::show_pim(qt, shared);
        });
    }

    fn set_standing(self: Pin<&mut Self>, entry: &QString, standing: &QString) {
        let entry = entry.to_string().trim().to_ascii_lowercase();
        // One address or pattern: never read as a list.
        self.set_standing_of(&QString::from(&serde_json::json!([entry]).to_string()), standing);
    }

    fn standing(&self, address: &QString) -> QString {
        QString::from(porch::Senders::load(&load_config()).who(&address.to_string()).id())
    }

    fn standing_of(&self, addresses: &QString) -> QString {
        QString::from(&crate::senders::standing_json(&addresses.to_string()))
    }

    fn set_standing_of(self: Pin<&mut Self>, addresses: &QString, standing: &QString) {
        let (addresses, standing) = (addresses.to_string(), standing.to_string());
        self.mail_act(move |qt, shared| standing_said(qt, shared, crate::senders::set_standing_of(&addresses, &standing)));
    }

    fn set_person(self: Pin<&mut Self>, key: &QString, standing: &QString) {
        let (key, standing) = (key.to_string(), standing.to_string());
        self.mail_act(move |qt, shared| standing_said(qt, shared, crate::senders::set_person(&key, &standing)));
    }

    fn add_mail_line(mut self: Pin<&mut Self>, key: &QString, budget: &QString) {
        let (key, budget) = (key.to_string(), budget.to_string());
        let world = World::load();
        let outcome = (|| {
            let ledger = world.ledger().ok_or_else(|| tr().text("ui-no-budgets", None))?;
            let path = world.ledger_path().ok_or_else(|| tr().text("ui-no-budgets", None))?;
            let mail = world.mail_lines(&ledger);
            let found = mail.iter().find(|l| l.key == key).ok_or_else(|| tr().text("note-no-amount", None))?;
            let line = found.line(&budget).ok_or_else(|| tr().text("note-no-amount", None))?;
            let origin = say("budget-origin-mail", &[("subject", found.subject.clone()), ("sender", found.sender.clone()), ("date", sioul_core::zone::now().date().to_string())]);
            // "Added" only when it was: the same payment a line holds already writes nothing.
            let (_, written) = budget::record_line_once(&path, &line, &origin)?;
            Ok::<String, String>(say(if written { "ui-line-added" } else { "ui-line-already" }, &[("budget", ledger.budget_title(&budget).to_string())]))
        })();
        let line = outcome.unwrap_or_else(|e| e);
        self.as_mut().set_status(QString::from(&line));
        show(&self.qt_thread(), &self.shared());
    }

    fn ignore_mail_line(mut self: Pin<&mut Self>, key: &QString) {
        let path = MoneyState::default_path();
        let mut state = MoneyState::load(&path);
        state.ignored.insert(key.to_string());
        let line = match state.save(&path) {
            Ok(()) => tr().text("ui-line-ignored", None),
            Err(e) => e,
        };
        self.as_mut().set_status(QString::from(&line));
        show(&self.qt_thread(), &self.shared());
    }

    fn discover(self: Pin<&mut Self>, address: &QString) {
        self.find_servers(address, false);
    }

    fn discover_at_microsoft(self: Pin<&mut Self>, address: &QString) {
        self.find_servers(address, true);
    }

    /// `discover`, or, `at_microsoft`, Microsoft's servers for an address you say is there.
    fn find_servers(mut self: Pin<&mut Self>, address: &QString, at_microsoft: bool) {
        let address = address.to_string().trim().to_ascii_lowercase();
        let qt = self.qt_thread();
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        self.as_mut().set_found(QString::default());
        crate::spawn_named("backend", move || {
            // An account at Microsoft already (signed in again, or switched from a password):
            // Microsoft's, whatever discovery would find for its domain (one whose MX is a filtering service's).
            // Said to be at Microsoft: the same, its kind left to the sign-in.
            let said = at_microsoft.then_some(sioul_sync::discover::MicrosoftKind::Unknown);
            let known = said.or_else(|| load_config().every_account().find(|a| a.kind == config::AccountKind::Imap && a.address.as_deref() == Some(address.as_str()) && a.host.as_deref().is_some_and(sioul_sync::microsoft::is_imap_host)).map(|a| match (a.is_microsoft(), a.is_microsoft_work()) {
                (true, false) => sioul_sync::discover::MicrosoftKind::Personal,
                (true, true) => sioul_sync::discover::MicrosoftKind::Work,
                _ => sioul_sync::discover::MicrosoftKind::Unknown,
            }));
            let found = match known {
                Some(kind) => Ok(sioul_sync::discover::microsoft_found(&address, kind)),
                None => sioul_sync::discover(&address),
            };
            // Nothing found, or a search the network cut short: no refusal, the
            // form opens empty for the server's name to be typed, with what to
            // type (the provider's own name).
            let (found, unfound) = match found {
                Err(sioul_sync::SyncError::NotFound(domain)) => (Ok(sioul_sync::Found { host: String::new(), port: 993, security: Security::Tls, username: address.clone(), by: sioul_sync::FoundBy::Guess, smtp: None }), Some(("account-by-hand", domain))),
                Err(sioul_sync::SyncError::Said(sioul_sync::said::SEARCH_SLOW, domain)) => (Ok(sioul_sync::Found { host: String::new(), port: 993, security: Security::Tls, username: address.clone(), by: sioul_sync::FoundBy::Guess, smtp: None }), Some(("account-by-hand-slow", domain))),
                other => (other, None),
            };
            let result = found.map(|found| {
                let server = say(
                    "account-server",
                    &[
                        ("host", found.host.clone()),
                        ("port", found.port.to_string()),
                        ("security", tr().text(&format!("security-{}", found.security.as_str()), None)),
                    ],
                );
                // Gmail, or a domain whose mail Google keeps (its MX), or settings naming Google's server.
                let google = found.by == sioul_sync::FoundBy::Google || found.host.eq_ignore_ascii_case(sioul_sync::discover::GOOGLE_IMAP);
                // Said before the password is typed: Google's servers and Yahoo's take an
                // app password only, made on a page of theirs; else the general advice.
                let (hint, help_url) = sioul_sync::password_hint(&found.host);
                // Outlook.com, Microsoft 365: by their domains, their MX, or settings naming their server.
                let microsoft_kind = match found.by {
                    sioul_sync::FoundBy::Microsoft(kind) => Some(kind),
                    _ if sioul_sync::microsoft::is_imap_host(&found.host) => Some(sioul_sync::discover::MicrosoftKind::Unknown),
                    _ => None,
                };
                json(&FoundView {
                    by: match &unfound {
                        Some((words, domain)) => say(words, &[("domain", domain.clone())]),
                        None => say("account-found", &[("server", server), ("by", tr().text(found.by.message_id(), None))]),
                    },
                    hint: tr().text(hint, None),
                    help_url,
                    unfound: unfound.is_some(),
                    workspace: google && !sioul_sync::is_gmail(&address),
                    google,
                    google_key: google && gmail::has_own_key(&address),
                    microsoft: microsoft_kind.is_some(),
                    microsoft_kind: microsoft_kind.map_or("", |k| k.as_str()),
                    microsoft_key: microsoft_kind.is_some() && outlook::has_own_app(&address),
                    microsoft_admin: if microsoft_kind.is_some_and(|k| k != sioul_sync::discover::MicrosoftKind::Personal) { outlook::admin_text(&address) } else { String::new() },
                    host: found.host,
                    port: found.port,
                    security: found.security.as_str(),
                    login: found.username,
                })
            });
            let _ = qt.queue(move |mut sioul| {
                sioul.as_mut().set_form_busy(false);
                match result {
                    Ok(found) => sioul.as_mut().set_found(QString::from(&found)),
                    Err(e) => sioul.as_mut().set_form_error(QString::from(&e.sentence(tr(), &address))),
                }
            });
        });
    }

    fn add_account(mut self: Pin<&mut Self>, address: &QString, host: &QString, port: i32, security: &QString, login: &QString, password: &QString) {
        let (address, host, login, password) = (address.to_string().trim().to_ascii_lowercase(), host.to_string().trim().to_string(), login.to_string().trim().to_string(), password.to_string());
        let security = if security.to_string() == "starttls" { Security::Starttls } else { Security::Tls };
        let port = u16::try_from(port).ok().filter(|p| *p > 0).unwrap_or(if security == Security::Tls { 993 } else { 143 });
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        add_mail(&self.qt_thread(), &self.shared(), address, host, port, security, login, Some(password), None);
    }

    fn add_mail_account(mut self: Pin<&mut Self>, fields: &QString) {
        /// The mail form's fields, as it sends them.
        #[derive(serde::Deserialize)]
        struct Fields {
            address: String,
            host: String,
            port: i32,
            security: String,
            login: String,
            password: String,
            smtp_host: String,
            smtp_port: i32,
            smtp_security: String,
        }
        let Ok(fields) = serde_json::from_str::<Fields>(&fields.to_string()) else { return };
        let encryption = |named: &str| if named == "starttls" { Security::Starttls } else { Security::Tls };
        let security = encryption(&fields.security);
        let port = u16::try_from(fields.port).ok().filter(|p| *p > 0).unwrap_or(if security == Security::Tls { 993 } else { 143 });
        // The sending server, when one was typed: no port given is the usual one for its encryption.
        let smtp_host = fields.smtp_host.trim().to_string();
        let sending = (!smtp_host.is_empty()).then(|| Sending { host: smtp_host, port: u16::try_from(fields.smtp_port).ok().filter(|p| *p > 0), security: encryption(&fields.smtp_security) });
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        add_mail(&self.qt_thread(), &self.shared(), fields.address.trim().to_ascii_lowercase(), fields.host.trim().to_string(), port, security, fields.login.trim().to_string(), Some(fields.password), sending);
    }

    fn add_mail_like(mut self: Pin<&mut Self>, address: &QString, host: &QString, port: i32, security: &QString, login: &QString) {
        let (address, host, login) = (address.to_string().trim().to_ascii_lowercase(), host.to_string().trim().to_string(), login.to_string().trim().to_string());
        let security = if security.to_string() == "starttls" { Security::Starttls } else { Security::Tls };
        let port = u16::try_from(port).ok().filter(|p| *p > 0).unwrap_or(if security == Security::Tls { 993 } else { 143 });
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        add_mail(&self.qt_thread(), &self.shared(), address, host, port, security, login, None, None);
    }

    fn set_account_enabled(mut self: Pin<&mut Self>, id: &QString, on: bool) -> QString {
        let id = id.to_string();
        let config = load_config();
        let Some(account) = config.every_account().find(|a| a.id == id).cloned() else { return QString::from(&say("account-unknown", &[("id", id)])) };
        if let Err(e) = config::set_enabled(&config_path(), &id, on) {
            return QString::from(&e);
        }
        let (qt, shared) = (self.qt_thread(), self.shared());
        if account.kind == config::AccountKind::Dav {
            // Its calendars and address books leave the pages while it is off.
            sioul_core::vdir::set_account_off(&id, !on);
            if on {
                pim::start_dav_watchers(&qt, &shared);
            } else {
                pim::stop_dav_watcher(&shared, &id);
            }
        } else if on {
            start_watchers(&qt, &shared);
        } else if let Some(control) = shared.watchers.lock().ok().and_then(|mut w| w.remove(&id)) {
            control.stop();
        }
        // Switched off: what its last sync said goes with it, its card and the warm dot quiet
        // (review 45, R45-2: an old refusal kept the dot lit until a restart).
        if !on {
            forget_said(&shared, &id);
        }
        self.as_mut().set_status(QString::from(&say(if on { "account-on" } else { "account-off" }, &[("id", id)])));
        show(&qt, &shared);
        pim::show_pim(&qt, &shared);
        mail::show_mail(&qt, &shared);
        // Its task lists and calendars come or go: the plan follows.
        work::show_work(&qt, &shared);
        QString::default()
    }

    fn scout_account(mut self: Pin<&mut Self>, address: &QString) {
        let address = address.to_string().trim().to_ascii_lowercase();
        let qt = self.qt_thread();
        self.as_mut().set_scouting(true);
        self.as_mut().set_scouted(QString::default());
        crate::spawn_named("backend", move || {
            let config = load_config();
            let mine = |kind: config::AccountKind| config.every_account().find(|a| a.address.as_deref().map(str::to_lowercase).as_deref() == Some(address.as_str()) && a.kind == kind).cloned();
            let (mail_have, dav_have) = (mine(config::AccountKind::Imap), mine(config::AccountKind::Dav));
            // A Nextcloud's apps are asked with the password its calendars use.
            let password = dav_have.as_ref().and_then(|a| secret::password(a).ok());
            let login = dav_have.as_ref().and_then(|a| a.login().map(str::to_string)).unwrap_or_else(|| address.clone());
            let found = sioul_sync::scout::scout(&address, dav_have.as_ref().and_then(|a| a.host.as_deref()), password.as_deref().map(|p| (login.as_str(), p)));
            let mail = found.mail.as_ref().map(|m| {
                let server = say("account-server", &[("host", m.host.clone()), ("port", m.port.to_string()), ("security", tr().text(&format!("security-{}", m.security.as_str()), None))]);
                serde_json::json!({ "host": m.host, "port": m.port, "security": m.security.as_str(), "login": m.username, "line": server, "have": mail_have.as_ref().map(|a| a.id.clone()) })
            });
            let dav = found.dav.as_ref().map(|url| serde_json::json!({ "url": url, "have": dav_have.as_ref().map(|a| a.id.clone()) }));
            let nextcloud = found.nextcloud.as_ref().map(|n| {
                let apps: Vec<serde_json::Value> = n
                    .apps
                    .iter()
                    .filter_map(|a| sioul_sync::scout::known_app(a))
                    .map(|(id, in_sioul)| serde_json::json!({ "id": id, "title": tr().text(&format!("scout-app-{id}"), None), "in_sioul": in_sioul }))
                    .collect();
                serde_json::json!({ "product": n.product, "version": n.version, "server": n.server, "apps": apps, "asked": password.is_some() })
            });
            let answer = serde_json::json!({ "address": address, "mail": mail, "dav": dav, "nextcloud": nextcloud, "dav_password": password.is_some() }).to_string();
            let _ = qt.queue(move |mut sioul| {
                sioul.as_mut().set_scouting(false);
                sioul.as_mut().set_scouted(QString::from(&answer));
            });
        });
    }

    fn add_portal(mut self: Pin<&mut Self>, name: &QString, url: &QString) {
        let (id, url) = (config::slug(&name.to_string()), url.to_string().trim().to_string());
        let config = load_config();
        let outcome = if config.site(&id).is_some() {
            Err(say("account-exists", &[("id", id.clone())]))
        } else if id.is_empty() || !url.starts_with("https://") {
            // A site now, and a site's sign-in never travels in clear.
            Err(tr().text("site-https-only", None))
        } else {
            config::add_site(&config_path(), &id, &name.to_string(), &url).map(|()| say("account-portal-added", &[("id", id.clone()), ("url", url.clone())]))
        };
        match outcome {
            Ok(line) => self.as_mut().set_status(QString::from(&line)),
            Err(e) => self.as_mut().set_form_error(QString::from(&e)),
        }
        show(&self.qt_thread(), &self.shared());
    }

    fn set_account_password(mut self: Pin<&mut Self>, id: &QString, password: &QString, confirmed: &QString) {
        self.as_mut().set_form_busy(true);
        give_password(&self.qt_thread(), &self.shared(), id.to_string(), password.to_string(), confirmed.to_string());
    }

    fn set_account_servers(mut self: Pin<&mut Self>, id: &QString, fields: &QString) {
        /// The form's fields, as it sends them: a port of 0 is the usual one, no sending server ("") is found again.
        #[derive(serde::Deserialize)]
        struct Fields {
            host: String,
            port: i32,
            security: String,
            login: String,
            password: String,
            smtp_host: String,
            smtp_port: i32,
            smtp_security: String,
        }
        let Ok(fields) = serde_json::from_str::<Fields>(&fields.to_string()) else { return };
        let encryption = |named: &str| if named == "starttls" { Security::Starttls } else { Security::Tls };
        let port = |typed: i32| u16::try_from(typed).ok().filter(|p| *p > 0);
        let smtp_host = fields.smtp_host.trim().to_string();
        let servers = sioul_sync::servers::Servers {
            host: fields.host.trim().to_string(),
            port: port(fields.port),
            security: encryption(&fields.security),
            login: fields.login.trim().to_string(),
            sending: (!smtp_host.is_empty()).then(|| (smtp_host, port(fields.smtp_port), encryption(&fields.smtp_security))),
        };
        self.as_mut().set_form_busy(true);
        correct_servers(&self.qt_thread(), &self.shared(), id.to_string(), servers, fields.password);
    }

    fn remove_account(mut self: Pin<&mut Self>, id: &QString, delete_mail: bool) {
        let id = id.to_string();
        let shared = self.shared();
        let config = load_config();
        // A Microsoft account's mail is deleted once its watcher has ended: from now on
        // none starts for it, not even from another device's settings (`outlook::remove`).
        // Under the watchers' lock, which `start_watcher` holds while it looks.
        let microsoft = config.every_account().any(|a| a.id == id && a.is_microsoft());
        let watcher = shared.watchers.lock().ok().and_then(|mut watchers| {
            if microsoft && let Ok(mut removing) = shared.removing.lock() {
                removing.insert(id.clone());
            }
            watchers.remove(&id)
        });
        if let Some(control) = &watcher {
            control.stop();
        }
        // Its calendars' watcher too, before its lines are forgotten: a report between the two put
        // them back for an id that no longer exists (review 48, R48-6). A sync already running
        // still reports once when it ends, as a mail watcher's does.
        if config.every_account().any(|a| a.id == id && a.is_dav()) {
            pim::stop_dav_watcher(&shared, &id);
        }
        // Its last sync's lines, its mail's and its calendars', in the one place (review 47, R47-6).
        forget_said(&shared, &id);
        // Switched off, an account can be removed all the same.
        let line = match config.every_account().find(|a| a.id == id) {
            None => say("account-unknown", &[("id", id.clone())]),
            // Microsoft's: its sign-in forgotten, its mail too when you said so, on a
            // thread once its watcher has ended; the status line says it when done (outlook.rs).
            Some(account) if account.is_microsoft() => {
                outlook::remove(&self.qt_thread(), &shared, account.clone(), delete_mail, watcher);
                return;
            }
            Some(account) => {
                // The keyring keeps one password per login and server: another
                // account on the same (a cPanel host's mail and calendars) keeps it.
                let shared_password = config.every_account().any(|a| a.id != id && a.host == account.host && a.login() == account.login());
                let forgotten = if account.auth.as_deref() == Some("google") {
                    // Google's access goes back to it: the calendars' or the mail's, each its own.
                    let purpose = if account.is_dav() { sioul_sync::google::Purpose::Pim } else { sioul_sync::google::Purpose::Mail };
                    sioul_sync::google::revoke_for(purpose, account.address.as_deref().unwrap_or("")).map_err(|e| e.sentence(tr(), &id))
                } else if (account.syncs() || account.is_dav()) && !shared_password {
                    secret::forget(account).map_err(|e| e.sentence(tr(), &id))
                } else {
                    Ok(())
                };
                match forgotten.and_then(|()| config::remove_account(&config_path(), &id)) {
                    Ok(()) => say("account-removed", &[("id", id.clone()), ("path", account.maildir_path().display().to_string())]),
                    Err(e) => e,
                }
            }
        };
        self.as_mut().set_status(QString::from(&line));
        show(&self.qt_thread(), &shared);
        // Its calendars and task lists gone: the agenda and the plan follow.
        pim::show_pim(&self.qt_thread(), &shared);
        work::show_work(&self.qt_thread(), &shared);
    }

    fn set_priority(mut self: Pin<&mut Self>, id: &QString, priority: &QString) {
        let id = id.to_string();
        let line = match Priority::parse(&priority.to_string()) {
            Some(priority) => match config::set_priority(&config_path(), &id, priority) {
                Ok(()) => say("ui-priority-set", &[("id", id), ("priority", tr().text(&format!("priority-{}", priority.as_str()), None))]),
                Err(e) => e,
            },
            None => return,
        };
        self.as_mut().set_status(QString::from(&line));
        show(&self.qt_thread(), &self.shared());
    }

    fn open_folder(self: Pin<&mut Self>, account: &QString, folder: &QString, rows: i32, query: &QString) {
        let shared = self.shared();
        if let Ok(mut open) = shared.open_folder.lock() {
            // A page at least: an older window's `false` asks for one.
            let rows = usize::try_from(rows).unwrap_or(0).max(sioul_core::view::FOLDER_PAGE);
            *open = Some(mail::OpenFolder { account: account.to_string(), folder: folder.to_string(), rows, query: query.to_string() });
        }
        // A folder instead of the mailbox: the mailbox is not made meanwhile.
        if let Ok(mut open) = shared.open_mailbox.lock() {
            *open = None;
        }
        mail::show_mail(&self.qt_thread(), &shared);
    }

    fn open_mailbox(self: Pin<&mut Self>, ask: &QString) {
        let shared = self.shared();
        let ask = ask.to_string();
        let mut asked: Option<sioul_core::mailbox::Ask> = (!ask.trim().is_empty()).then(|| serde_json::from_str(&ask).unwrap_or_default());
        if let Some(asked) = &mut asked {
            // The window's list holds nothing: every page is new to it.
            if let Ok(mut held) = shared.mailbox_pages.lock() {
                mail::asked_fresh(asked, &mut held);
            }
            mail::keep_mailbox_view(asked);
            if let Ok(mut open) = shared.open_folder.lock() {
                *open = None;
            }
        }
        let shown = asked.is_some();
        if let Ok(mut open) = shared.open_mailbox.lock() {
            *open = asked;
        }
        if shown {
            mail::show_mail(&self.qt_thread(), &shared);
        }
    }

    fn mailbox_view(&self) -> QString {
        QString::from(&mail::mailbox_view())
    }

    fn tick_mail_areas(self: Pin<&mut Self>, areas: &QString) {
        // What now is for as kept (`nowkept`): never made on the window's thread.
        let (areas, stamp) = (areas.to_string(), sioul_core::zone::now().timestamp().as_second());
        crate::nowkept::with_mode(&self.shared(), move |mode| mail::tick_mailbox_areas(&areas, mode, stamp));
    }

    fn mail_areas_as_hours(self: Pin<&mut Self>) {
        mail::mailbox_areas_as_hours();
    }

    fn switch_mail_address(self: Pin<&mut Self>, id: &QString, on: bool) {
        mail::switch_mailbox_address(&id.to_string(), on);
    }

    fn switch_mail_threads(self: Pin<&mut Self>, list: &QString, on: bool) {
        mail::switch_mail_threads(&list.to_string(), on);
    }

    fn bring_folders(self: Pin<&mut Self>) {
        let shared = self.shared();
        let now = std::time::Instant::now();
        let due = shared.folders_asked.lock().is_ok_and(|mut asked| mail::bring_due(&mut asked, now));
        if due {
            mail::bring_folders(&shared);
        }
    }

    fn set_account_colour(mut self: Pin<&mut Self>, id: &QString, colour: i32) -> QString {
        let colour = u8::try_from(colour).ok();
        let said = match config::set_colour(&config_path(), &id.to_string(), colour) {
            Ok(()) => String::new(),
            Err(e) => e,
        };
        if !said.is_empty() {
            self.as_mut().set_status(QString::from(&said));
        }
        show(&self.qt_thread(), &self.shared());
        QString::from(&said)
    }

    fn opened(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.mail_act(move |qt, shared| {
            let here_only = mail::opened(qt, shared, &key);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().message_opened(QString::from(&key), here_only));
        });
    }

    fn act(self: Pin<&mut Self>, key: &QString, action: &QString, target: &QString) {
        let (key, action, target) = (key.to_string(), action.to_string(), target.to_string());
        self.mail_act(move |qt, shared| mail::act(qt, shared, &key, &action, &target));
    }

    fn forged_folder(self: Pin<&mut Self>, account: &QString, name: &QString, create: bool, key: &QString) {
        mail::forged_folder(&self.qt_thread(), &self.shared(), account.to_string(), name.to_string(), create, key.to_string());
    }

    fn act_many(self: Pin<&mut Self>, keys: &QString, action: &QString) {
        let (rows, action) = (mail::rows_of(&keys.to_string()), action.to_string());
        self.mail_act(move |qt, shared| mail::act_many(qt, shared, &rows, &action));
    }

    fn move_messages(self: Pin<&mut Self>, keys: &QString, account: &QString, folder: &QString) {
        let (rows, account, folder) = (mail::rows_of(&keys.to_string()), account.to_string(), folder.to_string());
        self.mail_act(move |qt, shared| mail::move_many(qt, shared, &rows, &account, &folder));
    }

    fn unsubscribe(self: Pin<&mut Self>, key: &QString) -> QString {
        let world = World::load();
        let triaged = world.judge(&key.to_string()).map(|(_, triaged)| triaged);
        QString::from(&mail::unsubscribe(&self.qt_thread(), &self.shared(), &world.config, &world.senders, triaged))
    }

    fn undo(mut self: Pin<&mut Self>) {
        // A Send or a Discard still on the drafts' line has no Undo of its own yet: undoing now
        // would undo an older act (review 12 R12-9). Said; pressed again once it is offered.
        if self.shared().drafts_writer.acts() {
            self.as_mut().set_status(QString::from(&say("compose-undo-wait", &[])));
            return;
        }
        // A mail act pressed a moment ago still being made on its worker: the Undo goes after
        // it, in the same queue, so that it undoes that act (the line on screen may still name
        // the one before for that moment; review 97 R97-4). Not spam and « It is forged /
        // genuine » schedule from a thread of their own after the worker is idle again: an
        // Undo pressed then undoes the act before them, as it always did.
        let shared = self.shared();
        if !shared.mail_acts.idle() {
            self.mail_act(|qt, shared| {
                if let Some(draft) = mail::undo(qt, shared) {
                    let _ = qt.queue(move |mut sioul| sioul.as_mut().compose_requested(QString::from(&draft)));
                }
            });
            return;
        }
        if let Some(draft) = mail::undo(&self.qt_thread(), &shared) {
            self.as_mut().compose_requested(QString::from(&draft));
        }
    }

    fn flush(self: Pin<&mut Self>) {
        // Closing has begun: no font added from the configuration's listener from now on.
        self.shared().closing.store(true, Ordering::SeqCst);
        // How the pages were left, written by its own thread at once (`viewstate`).
        let views = self.shared().view_writer.clone();
        views.flush();
        // The kept reading's copy for the next start, on its own thread, waited for below.
        let copied = crate::work::keep_copy_now(&self.shared());
        // The settings asked a moment ago: written before Sioul goes, three seconds at most
        // (`settingswriter`; they are written at once, so mostly done by now).
        // What is still not written then is kept on disk for the next start (review 10 R10-5).
        settle_settings(&self.shared(), std::time::Duration::from_secs(3));
        // The drafts' last saves (`draftswriter`): written at once, three seconds at most.
        // What still waits then is kept on disk for the next start (review 11 R11-3).
        settle_drafts(&self.shared(), std::time::Duration::from_secs(3));
        // The tasks' changes on their way: written, three seconds at most; what is left is kept
        // on disk and sent at the next start (`taskwrites`, review F5).
        crate::taskwrites::wait_idle(&self.shared().task_writes, std::time::Duration::from_secs(3));
        // The event card's changes and the forms' saves on their way (`eventwrites`).
        self.shared().event_writes.wait_idle(std::time::Duration::from_secs(3));
        self.shared().form_writes.wait_idle(std::time::Duration::from_secs(3));
        // A site's file just given its place: checked, then written there.
        crate::downloads::wait_idle(std::time::Duration::from_secs(10));
        // A mail act pressed a moment ago, then an Undo's putting back, on their way.
        self.shared().mail_acts.wait_idle(std::time::Duration::from_secs(3));
        self.shared().undo_writes.wait_idle(std::time::Duration::from_secs(3));
        // Settings ▸ Sharing's act pressed a moment ago (« Stop sharing », a part, a device's files):
        // it waits for the exchange running, so a longer bound; past it, said in the log (review 97 R97-2).
        self.shared().share_acts.wait_idle(std::time::Duration::from_secs(10));
        // The window closes: its view's write waited for, two seconds at most, by then mostly done.
        views.wait_idle(std::time::Duration::from_secs(2));
        // The kept reading's copy: two seconds at most; cut by the end, the last copy stays whole.
        let _ = copied.recv_timeout(std::time::Duration::from_secs(2));
        mail::flush(&self.shared());
        // A text's Read waiting for its ten seconds: read in Texts now.
        crate::notices::flush();
        securitykey::closing();
    }

    fn compose(mut self: Pin<&mut Self>, kind: &QString, key: &QString, account: &QString) -> QString {
        match mail::compose(&kind.to_string(), &key.to_string(), &account.to_string()) {
            Ok(id) => {
                mail::show_mail(&self.qt_thread(), &self.shared());
                QString::from(&id)
            }
            Err(e) => {
                self.as_mut().set_status(QString::from(&e));
                QString::default()
            }
        }
    }

    fn draft(&self, id: &QString) -> QString {
        QString::from(&mail::draft(&id.to_string()).unwrap_or_default())
    }

    fn save_draft(self: Pin<&mut Self>, edit: &QString) -> QString {
        let edit = edit.to_string();
        // Only its name is read here; the rest, the draft's file, on the drafts' writer.
        let Some(id) = mail::draft_edit_id(&edit) else { return QString::from(&tr().text("mail-draft-gone", None)) };
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Save { id, edit });
        QString::default()
    }

    fn attach(self: Pin<&mut Self>, id: &QString, url: &QString) -> QString {
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Attach { id: id.to_string(), url: url.to_string() });
        QString::default()
    }

    fn text_picture(self: Pin<&mut Self>, id: &QString, url: &QString) -> bool {
        let url = url.to_string();
        let bytes = if url.is_empty() { crate::clipboard_picture() } else { Some(Vec::new()) };
        let Some(bytes) = bytes else { return false };
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Picture { id: id.to_string(), url, bytes });
        true
    }

    fn detach(self: Pin<&mut Self>, id: &QString, index: i32, forwarded: bool) {
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Detach { id: id.to_string(), index, forwarded });
    }

    fn preview(&self, markdown: &QString) -> QString {
        QString::from(&sioul_core::compose::markdown_html(&markdown.to_string()))
    }

    fn mail_preview(&self, id: &QString, markdown: &QString) -> QString {
        QString::from(&sioul_core::textpictures::preview(&id.to_string(), &markdown.to_string()))
    }

    fn signature_below(&self, id: &QString, account: &QString) -> QString {
        QString::from(&crate::mail::signature_below(&id.to_string(), &account.to_string()))
    }

    fn quote_below(&self, id: &QString) -> QString {
        QString::from(&crate::mail::quote_below(&id.to_string()))
    }

    fn quote_in_text(&self, id: &QString) -> QString {
        QString::from(&crate::mail::quote_in_text(&id.to_string()))
    }

    fn pasted_markdown(&self) -> QString {
        QString::from(&crate::clipboard_html().and_then(|html| sioul_core::frommarkup::pasted(&html)).unwrap_or_default())
    }

    fn signature_swapped(&self, body: &QString, before: &QString, after: &QString) -> QString {
        let (before, after) = (before.to_string(), after.to_string());
        QString::from(&sioul_core::compose::Draft::signature_swapped(&body.to_string(), Some(before.as_str()), Some(after.as_str())))
    }

    fn description_html(&self, markdown: &QString, tickable: bool) -> QString {
        let markdown = markdown.to_string();
        QString::from(&if tickable { sioul_core::description::description_html_tickable(&markdown) } else { sioul_core::description::description_html(&markdown) })
    }

    fn check_item(self: Pin<&mut Self>, kind: &QString, key: &QString, line: i32, state: &QString) -> QString {
        self.tick_item(kind, key, line, state, &QString::default())
    }

    fn ticked_notes(&self, notes: &QString, line: i32, state: &QString) -> QString {
        let Ok(line) = usize::try_from(line) else { return QString::from(&serde_json::json!({ "error": tr().text("checklist-stale", None) }).to_string()) };
        QString::from(&work::ticked_json(&notes.to_string(), line, &state.to_string()))
    }

    fn tick_item(self: Pin<&mut Self>, kind: &QString, key: &QString, line: i32, state: &QString, words: &QString) -> QString {
        let (key, state, words) = (key.to_string(), state.to_string(), words.to_string());
        let Ok(line) = usize::try_from(line) else { return QString::from(&tr().text("checklist-stale", None)) };
        QString::from(&if kind.to_string() == "event" { pim::check_event_item(&self.qt_thread(), &self.shared(), &key, line, &state) } else { work::check_item(&self.qt_thread(), &self.shared(), &key, line, &state, &words) })
    }

    fn send(self: Pin<&mut Self>, id: &QString) -> QString {
        // Sent as it was last typed: after its own writes, on the drafts' line, never waited for
        // here (review 11 R11-1); what comes of it said by `draft_written` ("key", "sent").
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Send { id: id.to_string() });
        QString::default()
    }

    fn discard(self: Pin<&mut Self>, id: &QString) {
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Discard { id: id.to_string() });
    }

    fn draft_closed(self: Pin<&mut Self>, id: &QString) {
        // After its last save, on the drafts' writer: an empty draft goes (`mail::closed`).
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Closed { id: id.to_string() });
    }

    fn place(&self, key: &QString) -> QString {
        QString::from(&mail::place(&key.to_string()))
    }

    fn source(&self, key: &QString) -> QString {
        QString::from(&mail::source(&key.to_string()))
    }

    fn signature_call(&self, action: &QString, args: &QString) -> i32 {
        crate::signatures::call(&self.qt_thread(), &self.shared(), &action.to_string(), &args.to_string())
    }

    fn signature_preview(&self, form: &QString) -> QString {
        QString::from(&crate::signatures::preview(&form.to_string()))
    }

    fn grab_folder(&self) -> QString {
        QString::from(&std::env::var("SIOUL_GRAB").unwrap_or_default())
    }

    fn search_contacts(self: Pin<&mut Self>, query: &QString) {
        let shared = self.shared();
        if let Ok(mut state) = shared.pim.lock() {
            state.filter.name = query.to_string();
            let _ = state.filter.save(&sioul_core::contactfilter::Filter::default_path());
        }
        pim::show_pim(&self.qt_thread(), &shared);
    }

    fn load_contact_photo(self: Pin<&mut Self>, url: &QString) {
        pim::load_contact_photo(&self.qt_thread(), &self.shared(), &url.to_string());
    }

    fn read_hours(&self, text: &QString) -> QString {
        QString::from(&crate::offices::read_hours(&text.to_string()))
    }

    fn hours_act(&self, token: &QString, act: &QString, json: &QString) {
        let (qt, shared, token, act, json) = (self.qt_thread(), self.shared(), token.to_string(), act.to_string(), json.to_string());
        let queue = shared.form_writes.clone();
        queue.put(
            "formwrites",
            Box::new(move || {
                // An act that breaks is still answered, so that its button never waits for good.
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::offices::act(&qt, &shared, &act, &json)))
                    .unwrap_or_else(|_| serde_json::json!({ "kind": "hours", "act": act, "error": tr().text("task-save-failed-unknown", None) }).to_string());
                let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn look_up_hours(self: Pin<&mut Self>, key: &QString, asked: &QString) {
        crate::offices::look_up(&self.qt_thread(), &key.to_string(), &asked.to_string());
    }

    fn place_search_begin(self: Pin<&mut Self>) {
        crate::placesearch::begin(&self.qt_thread());
    }

    fn search_places(self: Pin<&mut Self>, asked: &QString) {
        crate::placesearch::search(&self.qt_thread(), &self.shared(), &asked.to_string());
    }

    fn make_place_card(self: Pin<&mut Self>, place: &QString, press: i32) {
        crate::placesearch::make(&self.qt_thread(), &self.shared(), &place.to_string(), u64::try_from(press).unwrap_or(0));
    }

    fn delete_contact(self: Pin<&mut Self>, key: &QString) {
        pim::delete_contact(&self.qt_thread(), &self.shared(), &key.to_string());
    }

    fn show_contacts_category(self: Pin<&mut Self>, category: &QString) {
        let shared = self.shared();
        if let Ok(mut state) = shared.pim.lock() {
            // A group's name pressed: that group alone shown.
            state.filter.groups = if category.is_empty() { Vec::new() } else { vec![category.to_string()] };
            state.filter.group.clear();
            state.filter.ungrouped = false;
            let _ = state.filter.save(&sioul_core::contactfilter::Filter::default_path());
        }
        pim::show_pim(&self.qt_thread(), &shared);
    }

    fn set_contacts_filter(self: Pin<&mut Self>, filter: &QString) {
        let shared = self.shared();
        if let Ok(asked) = serde_json::from_str::<sioul_core::contactfilter::Filter>(&filter.to_string())
            && let Ok(mut state) = shared.pim.lock()
        {
            state.filter = asked;
            let _ = state.filter.save(&sioul_core::contactfilter::Filter::default_path());
        }
        pim::show_pim(&self.qt_thread(), &shared);
    }

    fn contacts_batch_plan(self: Pin<&mut Self>, asked: &QString) -> QString {
        QString::from(&crate::contactbatch::plan(&self.shared(), &asked.to_string()))
    }

    fn run_contacts_batch(self: Pin<&mut Self>, asked: &QString) -> QString {
        QString::from(&crate::contactbatch::run(&self.qt_thread(), &self.shared(), &asked.to_string()))
    }

    fn stop_contacts_batch(self: Pin<&mut Self>) {
        crate::contactbatch::stop();
    }

    fn read_contacts_batches(self: Pin<&mut Self>) {
        crate::contactbatch::show_batches(&self.qt_thread());
    }

    fn undo_contacts_batch(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::contactbatch::undo(&self.qt_thread(), &self.shared(), &id.to_string()))
    }

    fn merge_question(&self, from: &QString, into: &QString) -> QString {
        QString::from(&crate::addressbooks::merge_question(&from.to_string(), &into.to_string()))
    }

    fn set_book_groups(self: Pin<&mut Self>, place: &QString, on: bool) -> QString {
        QString::from(&crate::addressbooks::set_groups(&self.qt_thread(), &self.shared(), &place.to_string(), on))
    }

    fn address_books_setup(&self) -> QString {
        QString::from(&crate::addressbooks::setup())
    }

    fn make_address_book(self: Pin<&mut Self>, asked: &QString) -> QString {
        QString::from(&crate::addressbooks::make(&self.qt_thread(), &self.shared(), &asked.to_string()))
    }

    fn rename_address_book(self: Pin<&mut Self>, place: &QString, name: &QString) -> QString {
        QString::from(&crate::addressbooks::rename(&self.qt_thread(), &self.shared(), &place.to_string(), &name.to_string()))
    }

    fn address_book_removal(&self, place: &QString) -> QString {
        QString::from(&crate::addressbooks::removal(&place.to_string()))
    }

    fn remove_address_book(self: Pin<&mut Self>, place: &QString, how: &QString) -> QString {
        QString::from(&crate::addressbooks::remove(&self.qt_thread(), &self.shared(), &place.to_string(), &how.to_string()))
    }

    fn read_book_sharing(self: Pin<&mut Self>, place: &QString) {
        crate::addressbooks::sharing(&self.qt_thread(), &self.shared(), &place.to_string(), crate::addressbooks::Change::Read);
    }

    fn share_book(self: Pin<&mut Self>, place: &QString, who: &QString, write: bool) {
        crate::addressbooks::sharing(&self.qt_thread(), &self.shared(), &place.to_string(), crate::addressbooks::Change::Share { who: who.to_string(), write });
    }

    fn unshare_book(self: Pin<&mut Self>, place: &QString, sharee: &QString) {
        crate::addressbooks::sharing(&self.qt_thread(), &self.shared(), &place.to_string(), crate::addressbooks::Change::Unshare(sharee.to_string()));
    }

    fn export_contacts(self: Pin<&mut Self>, asked: &QString, url: &QString) -> QString {
        QString::from(&crate::contactexport::export(&self.qt_thread(), &self.shared(), &asked.to_string(), &url.to_string()))
    }

    fn import_contacts(self: Pin<&mut Self>, path: &QString) {
        crate::contactimport::read(&self.qt_thread(), &self.shared(), &path.to_string(), false);
    }

    fn separate_contacts_import(self: Pin<&mut Self>, separator: &QString) {
        crate::contactimport::separate(&self.qt_thread(), &separator.to_string());
    }

    fn plan_contacts_import(self: Pin<&mut Self>, asked: &QString) {
        crate::contactimport::plan(&self.qt_thread(), &self.shared(), &asked.to_string());
    }

    fn run_contacts_import(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::contactimport::run(&self.qt_thread(), &self.shared()))
    }

    fn close_contacts_import(self: Pin<&mut Self>) {
        crate::contactimport::close(&self.qt_thread());
    }

    fn find_duplicates(self: Pin<&mut Self>) {
        crate::duplicates::find(&self.qt_thread(), &self.shared());
    }

    fn clean_contacts(self: Pin<&mut Self>, keys: &QString) -> QString {
        QString::from(&crate::duplicates::clean(&self.qt_thread(), &self.shared(), &keys.to_string()))
    }

    fn merge_contacts(self: Pin<&mut Self>, lead: &QString, other: &QString, groups: bool) -> QString {
        QString::from(&crate::duplicates::merge(&self.qt_thread(), &self.shared(), &lead.to_string(), &other.to_string(), groups))
    }

    fn duplicates_merge_ask(self: Pin<&mut Self>, lead: &QString, other: &QString) -> QString {
        QString::from(&crate::duplicates::merge_ask(&self.shared(), &lead.to_string(), &other.to_string()))
    }

    fn not_same_contacts(self: Pin<&mut Self>, first: &QString, second: &QString) -> QString {
        QString::from(&crate::duplicates::not_same(&self.qt_thread(), &self.shared(), &first.to_string(), &second.to_string()))
    }

    fn undo_contacts(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::duplicates::undo(&self.qt_thread(), &self.shared(), &id.to_string()))
    }

    fn show_days(self: Pin<&mut Self>, from: &QString, days: i32, upcoming: bool, comes: bool) {
        let shared = self.shared();
        if let Ok(mut state) = shared.pim.lock() {
            state.from = from.to_string().parse().unwrap_or_else(|_| sioul_core::zone::now().date());
            // What comes loads on as it is scrolled (`agenda::COMES_MOST`); the grids are a month at most.
            state.days = i64::from(days).clamp(1, crate::agenda::COMES_MOST);
            state.upcoming = upcoming;
            state.comes = comes;
        }
        crate::agenda::asked(&self.qt_thread(), &shared);
    }

    fn search_days(self: Pin<&mut Self>, words: &QString) {
        crate::agenda::search_days(&self.qt_thread(), &self.shared(), &words.to_string());
    }

    fn calendars(&self) -> QString {
        QString::from(&pim::calendars())
    }

    fn event_form(&self, key: &QString) -> QString {
        QString::from(&pim::event(&key.to_string()))
    }

    fn calendar_file_known(&self, calendar: &QString) -> QString {
        QString::from(&crate::calendarfile::known(&calendar.to_string()))
    }

    fn add_calendar_file(self: Pin<&mut Self>, calendar: &QString, categories: &QString) -> QString {
        QString::from(&crate::calendarfile::add(&self.qt_thread(), &self.shared(), &calendar.to_string(), &categories.to_string()))
    }

    fn close_calendar_file(self: Pin<&mut Self>) {
        crate::calendarfile::close(&self.qt_thread());
    }

    fn change_event(&self, key: &QString, order: &QString) {
        crate::eventwrites::change(&self.qt_thread(), &self.shared(), &key.to_string(), &order.to_string());
    }

    fn save_event(self: Pin<&mut Self>, key: &QString, edit: &QString, calendar: &QString) -> QString {
        let result = pim::save_event(&self.qt_thread(), &self.shared(), &key.to_string(), &edit.to_string(), &calendar.to_string());
        QString::from(&result.err().unwrap_or_default())
    }

    fn task_as_event(&self, uid: &QString, start: f64, end: f64) -> QString {
        QString::from(&crate::appointments::form(&self.shared(), &uid.to_string(), start as i64, end as i64))
    }

    fn task_to_event(self: Pin<&mut Self>, uid: &QString, block: &QString, edit: &QString, calendar: &QString) -> QString {
        QString::from(&crate::appointments::task_to_event(&self.qt_thread(), &self.shared(), &uid.to_string(), &block.to_string(), &edit.to_string(), &calendar.to_string()))
    }

    fn event_to_task_losses(&self, key: &QString) -> QString {
        QString::from(&crate::appointments::task_losses(&key.to_string()))
    }

    fn event_to_task(self: Pin<&mut Self>, key: &QString) -> QString {
        QString::from(&crate::appointments::event_to_task(&self.qt_thread(), &self.shared(), &key.to_string()))
    }

    fn event_reminder(&self, key: &QString, start: f64) -> QString {
        QString::from(&crate::remind::of_event(&key.to_string(), start as i64))
    }

    fn event_details(&self, key: &QString, start: f64) -> QString {
        QString::from(&crate::agenda::event_details(&key.to_string(), start as i64))
    }

    fn event_card(&self, key: &QString, start: f64) -> QString {
        QString::from(&crate::agenda::event_card(&self.shared(), &key.to_string(), start as i64))
    }

    fn need_item(&self, date: &QString, key: &QString) -> QString {
        QString::from(&crate::health::need_item(&date.to_string(), &key.to_string()))
    }

    fn dose_day(&self, date: &QString) -> QString {
        QString::from(&crate::health::dose_day(&date.to_string()))
    }

    fn appointment_view(&self, key: &QString, start: f64) -> QString {
        QString::from(&crate::agenda::appointment_card(&self.shared(), &key.to_string(), start as i64))
    }

    fn invitation_of(&self, key: &QString) -> QString {
        QString::from(&crate::pim::invitation_of(&self.shared(), &key.to_string()))
    }

    fn dated_act(&self, token: &QString, act: &QString, json: &QString) {
        let (qt, shared, token, act, json) = (self.qt_thread(), self.shared(), token.to_string(), act.to_string(), json.to_string());
        let queue = shared.form_writes.clone();
        queue.put(
            "formwrites",
            Box::new(move || {
                // An act that breaks is still answered, so that its button never waits for good.
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::dated::act(&qt, &shared, &act, &json)))
                    .unwrap_or_else(|_| serde_json::json!({ "kind": "dated", "act": act, "key": "", "problem": tr().text("task-save-failed-unknown", None) }).to_string());
                let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn agent_undo(&self, token: &QString, json: &QString) {
        let (qt, shared, token, json) = (self.qt_thread(), self.shared(), token.to_string(), json.to_string());
        let queue = shared.form_writes.clone();
        queue.put(
            "formwrites",
            Box::new(move || {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let (at, line) = (asked["at"].as_i64().unwrap_or_default(), asked["line"].as_str().unwrap_or_default().to_string());
                // An act that breaks is still answered, so that its button never waits for good.
                let problem = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::agents::undo_listed(&qt, &shared, at, &line))).unwrap_or_else(|_| tr().text("task-save-failed-unknown", None));
                let answer = serde_json::json!({ "kind": "agent-undo", "problem": problem }).to_string();
                let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn client_act(&self, token: &QString, act: &QString, json: &QString) {
        let (qt, shared, token, act, json) = (self.qt_thread(), self.shared(), token.to_string(), act.to_string(), json.to_string());
        let queue = shared.form_writes.clone();
        queue.put(
            "formwrites",
            Box::new(move || {
                // An act that breaks is still answered, so that its button never waits for good.
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::clientsview::act(&qt, &shared, &act, &json)))
                    .unwrap_or_else(|_| serde_json::json!({ "kind": "client-file", "act": act, "id": "", "problem": tr().text("task-save-failed-unknown", None) }).to_string());
                let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn letter_dates(self: Pin<&mut Self>, id: &QString, edit: &QString) -> QString {
        let problem = crate::dated::letter_dates(&id.to_string(), &edit.to_string());
        if problem.is_empty() {
            // The Porch's letters and the agenda's marks follow.
            let (qt, shared) = (self.qt_thread(), self.shared());
            show(&qt, &shared);
            crate::agenda::show_agenda(&qt, &shared);
        }
        QString::from(&problem)
    }

    fn task_card_choices(&self) -> QString {
        QString::from(&work::task_choices(&self.shared()))
    }

    fn relay_today(self: Pin<&mut Self>) {
        work::relay_today(&self.qt_thread(), &self.shared());
    }

    fn agenda_view(&self) -> QString {
        QString::from(&crate::agenda::view())
    }

    fn set_agenda_view(self: Pin<&mut Self>, view: &QString) -> QString {
        QString::from(&crate::agenda::set_view(&view.to_string()))
    }

    fn tick_step_areas(self: Pin<&mut Self>, areas: &QString) -> QString {
        let problem = crate::agenda::set_step_areas(Some(sioul_core::areas::Area::parse(&areas.to_string()).unwrap_or_default()));
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn step_areas_everything(self: Pin<&mut Self>) -> QString {
        let problem = crate::agenda::set_step_areas(None);
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn set_together(self: Pin<&mut Self>, ids: &QString, colours: &QString) {
        let ids: Vec<String> = serde_json::from_str(&ids.to_string()).unwrap_or_default();
        let colours: std::collections::BTreeMap<String, String> = serde_json::from_str(&colours.to_string()).unwrap_or_default();
        let (qt, shared) = (self.qt_thread(), self.shared());
        // Written off the window's thread (the standing rule of 15 December 2026), then the days read again.
        crate::spawn_named("together-view", move || {
            let problem = crate::agenda::set_together(&ids, &colours);
            if !problem.is_empty() {
                eprintln!("sioul: « Temps libre commun »: {problem}");
            }
            crate::agenda::show_agenda(&qt, &shared);
        });
    }

    fn save_rotation(self: Pin<&mut Self>, json: &QString) -> QString {
        let json = json.to_string();
        match crate::rotations::checked(&json).and_then(|r| crate::rotations::bag_given(&json).map(|b| (r, b))) {
            Ok((rotation, bag)) => {
                crate::rotations::save(&self.qt_thread(), &self.shared(), rotation, bag);
                QString::default()
            }
            Err(problem) => QString::from(&problem),
        }
    }

    fn change_turn(self: Pin<&mut Self>, key: &QString, holder: i32) {
        if let Ok(index) = usize::try_from(holder) {
            crate::rotations::change_turn(&self.qt_thread(), &self.shared(), key.to_string(), index);
        }
    }

    fn set_agenda_owner(self: Pin<&mut Self>, place: &QString, owner: &QString) {
        let (place, owner, qt, shared) = (place.to_string(), owner.to_string(), self.qt_thread(), self.shared());
        crate::spawn_named("agenda-owner", move || {
            let loaded = crate::work::loaded(&shared);
            match crate::together::choose_owner(&place, &owner, &loaded.contacts) {
                Ok(chosen) => crate::together::offer_owner_back(&qt, &shared, chosen),
                Err(problem) => set_status(&qt, problem),
            }
            crate::agenda::show_agenda(&qt, &shared);
            work::show_work(&qt, &shared);
        });
    }

    fn step_areas_as_hours(self: Pin<&mut Self>) -> QString {
        // What now is for on this device (as kept, `nowkept`), ticked as your word: it stays when the hours change.
        let problem = Arc::new(Mutex::new(String::new()));
        let (said, qt, shared) = (Arc::clone(&problem), self.qt_thread(), self.shared());
        crate::nowkept::with_mode(&self.shared(), move |mode| {
            *said.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = crate::agenda::set_step_areas(Some(sioul_core::areafilter::hours_say(mode)));
            crate::agenda::show_agenda(&qt, &shared);
        });
        let problem = problem.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        QString::from(&problem)
    }

    fn change_things(self: Pin<&mut Self>, things: &QString, asked: &QString) -> QString {
        QString::from(&crate::batch::apply(&self.qt_thread(), &self.shared(), &things.to_string(), &asked.to_string()))
    }

    // A turn of the agenda filter (15 December 2026: it took seconds on a phone): queued and
    // written by the filter's writer thread, never here; the page shows it at once from what it
    // holds, and every view follows once it is written (`agenda::turn_later`).
    fn turn_agendas_by_hand(self: Pin<&mut Self>, ids: &QString, on: bool) -> QString {
        let ids: Vec<String> = serde_json::from_str(&ids.to_string()).unwrap_or_default();
        crate::agenda::turn_later(&self.qt_thread(), &self.shared(), crate::agenda::Turned { ids, on, by_hand: true });
        QString::default()
    }

    fn turn_agendas(self: Pin<&mut Self>, ids: &QString, on: bool) -> QString {
        let ids: Vec<String> = serde_json::from_str(&ids.to_string()).unwrap_or_default();
        crate::agenda::turn_later(&self.qt_thread(), &self.shared(), crate::agenda::Turned { ids, on, by_hand: false });
        QString::default()
    }

    fn agendas_as_hours(self: Pin<&mut Self>) -> QString {
        let problem = crate::agenda::as_the_hours_say();
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        work::show_work(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn keep_agenda_hidden(self: Pin<&mut Self>, id: &QString, hidden: bool) -> QString {
        let problem = crate::agenda::keep_hidden(&id.to_string(), hidden);
        // Every view follows the one filter, the home card too.
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        work::show_work(&self.qt_thread(), &self.shared());
        crate::homecard::now(&self.shared().hours);
        QString::from(&problem)
    }

    fn agendas_setup(&self) -> QString {
        QString::from(&agendas_setup_view(&self.shared()))
    }

    fn set_agenda_busy(self: Pin<&mut Self>, id: &QString, counts: bool) -> QString {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let problem = crate::busytime::set(&qt, &shared, &id.to_string(), counts);
        if problem.is_empty() {
            // What holds your time changed: the plan, the hours, do-not-disturb, your availability.
            pim::show_pim(&qt, &shared);
            work::show_work(&qt, &shared);
            crate::homecard::now(&self.shared().hours);
        }
        QString::from(&problem)
    }

    fn set_subscription_field(self: Pin<&mut Self>, id: &QString, field: &QString, value: &QString) -> QString {
        QString::from(&crate::subscriptions::set_field(&self.qt_thread(), &self.shared(), &id.to_string(), &field.to_string(), &value.to_string()))
    }

    fn refresh_subscription(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::subscriptions::refresh_now(&self.qt_thread(), &self.shared(), &id.to_string()))
    }

    fn stop_subscription(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::subscriptions::stop(&self.qt_thread(), &self.shared(), &id.to_string()))
    }

    fn holidays_calendars(&self) -> QString {
        QString::from(&crate::subscriptions::holidays())
    }

    fn pause_sources(&self) -> QString {
        QString::from(&crate::series::sources())
    }

    fn take_child(self: Pin<&mut Self>, key: &QString, start: f64, who: &QString) -> QString {
        // A time of Unix seconds, as the card holds it (a whole number in a double).
        #[allow(clippy::cast_possible_truncation)]
        let start = start as i64;
        QString::from(&crate::children::take(&self.qt_thread(), &self.shared(), &key.to_string(), start, &who.to_string()))
    }

    fn set_child_kind(self: Pin<&mut Self>, key: &QString, kind: &QString) -> QString {
        QString::from(&crate::children::set_kind(&self.qt_thread(), &self.shared(), &key.to_string(), &kind.to_string()))
    }

    fn holder_questions(&self) -> QString {
        QString::from(&crate::children::questions())
    }

    fn set_standing_holder(self: Pin<&mut Self>, id: &QString, kind: &QString, who: &QString) -> QString {
        let Some(kind) = sioul_core::holders::Kind::parse(&kind.to_string()) else { return QString::from("") };
        let who = sioul_core::holders::Who::parse(&who.to_string());
        QString::from(&sioul_core::agendas::set_standing(&config_path(), &id.to_string(), kind, who).err().unwrap_or_default())
    }

    fn set_stand_in_agenda(self: Pin<&mut Self>, kind: &QString, place: &QString) -> QString {
        let Some(kind) = sioul_core::holders::Kind::parse(&kind.to_string()) else { return QString::from("") };
        let place = place.to_string();
        QString::from(&sioul_core::agendas::set_stand_in_agenda(&config_path(), kind, Some(place.as_str()).filter(|p| !p.is_empty())).err().unwrap_or_default())
    }

    fn use_agenda_set(self: Pin<&mut Self>, name: &QString) -> QString {
        let problem = crate::agenda::use_set(&name.to_string());
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        work::show_work(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn keep_agenda_set(self: Pin<&mut Self>, name: &QString, agendas: &QString, times: &QString) -> QString {
        let agendas: Option<Vec<String>> = serde_json::from_str(&agendas.to_string()).ok().flatten();
        let times: Vec<String> = serde_json::from_str(&times.to_string()).unwrap_or_default();
        let problem = crate::agenda::keep_set(&name.to_string(), agendas, times);
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        work::show_work(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn agenda_act(&self, token: &QString, act: &QString, json: &QString) {
        let (qt, shared, token, act, json) = (self.qt_thread(), self.shared(), token.to_string(), act.to_string(), json.to_string());
        let queue = shared.form_writes.clone();
        queue.put(
            "formwrites",
            Box::new(move || {
                // An act that breaks is still answered, so that its form never waits for good.
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match act.as_str() {
                    "new" => match crate::servers::make(&qt, &shared, &json) {
                        Ok(place) => serde_json::json!({ "place": place, "problem": "" }),
                        Err(problem) => serde_json::json!({ "place": "", "problem": problem }),
                    },
                    "subscribe" => serde_json::from_str::<serde_json::Value>(&crate::subscriptions::subscribe(&qt, &shared, &json)).unwrap_or_default(),
                    _ => serde_json::json!({ "problem": tr().text("task-save-failed-unknown", None) }),
                }));
                let mut answer = made.unwrap_or_else(|_| serde_json::json!({ "problem": tr().text("task-save-failed-unknown", None) }));
                answer["kind"] = serde_json::json!("agenda");
                answer["act"] = serde_json::json!(act);
                let answer = answer.to_string();
                let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn rename_agenda(self: Pin<&mut Self>, id: &QString, name: &QString) -> QString {
        QString::from(&crate::servers::rename(&self.qt_thread(), &self.shared(), &id.to_string(), &name.to_string()))
    }

    fn recolour_agenda(self: Pin<&mut Self>, id: &QString, colour: &QString) -> QString {
        QString::from(&crate::servers::recolour(&self.qt_thread(), &self.shared(), &id.to_string(), &colour.to_string()))
    }

    fn agenda_removal(&self, id: &QString) -> QString {
        QString::from(&crate::servers::removal(&id.to_string()))
    }

    fn remove_agenda_as(self: Pin<&mut Self>, id: &QString, how: &QString) -> QString {
        QString::from(&crate::servers::remove(&self.qt_thread(), &self.shared(), &id.to_string(), &how.to_string()))
    }

    fn removed_copies(&self) -> QString {
        QString::from(&crate::servers::copies())
    }

    fn refused_log(&self, filter: &QString) -> QString {
        QString::from(&crate::refused::log_json(&filter.to_string()))
    }

    fn refused_entry(&self, key: &QString) -> QString {
        QString::from(&crate::refused::entry_json(&key.to_string()))
    }

    fn refused_of(&self, item: &QString) -> QString {
        QString::from(&crate::refused::of_item(&item.to_string()))
    }

    fn refused_act(self: Pin<&mut Self>, key: &QString, way: &QString, arg: &QString) -> QString {
        QString::from(&crate::refused::act(&self.qt_thread(), &self.shared(), &key.to_string(), &way.to_string(), &arg.to_string()))
    }

    fn put_back_copy(self: Pin<&mut Self>, file: &QString, into: &QString) -> QString {
        QString::from(&crate::servers::put_back(&self.qt_thread(), &self.shared(), &file.to_string(), &into.to_string()))
    }

    fn save_removed_copy(self: Pin<&mut Self>, file: &QString, url: &QString) -> QString {
        QString::from(&crate::servers::save_copy(&self.qt_thread(), &self.shared(), &file.to_string(), &url.to_string()))
    }

    fn forget_removed_copy(self: Pin<&mut Self>, file: &QString) -> QString {
        QString::from(&crate::servers::forget_copy(&file.to_string()))
    }

    fn read_agenda_sharing(self: Pin<&mut Self>, id: &QString) {
        crate::servers::sharing(&self.qt_thread(), &self.shared(), &id.to_string(), crate::servers::Change::Read);
    }

    fn share_agenda(self: Pin<&mut Self>, id: &QString, who: &QString, access: &QString) {
        let access = match access.to_string().as_str() {
            "write" => sioul_sync::calendars::Access::Write,
            "busy" => sioul_sync::calendars::Access::Busy,
            _ => sioul_sync::calendars::Access::Read,
        };
        crate::servers::sharing(&self.qt_thread(), &self.shared(), &id.to_string(), crate::servers::Change::Share { who: who.to_string(), access, role: String::new() });
    }

    fn unshare_agenda(self: Pin<&mut Self>, id: &QString, sharee: &QString) {
        crate::servers::sharing(&self.qt_thread(), &self.shared(), &id.to_string(), crate::servers::Change::Unshare(sharee.to_string()));
    }

    fn agenda_link(self: Pin<&mut Self>, id: &QString, on: bool) {
        crate::servers::sharing(&self.qt_thread(), &self.shared(), &id.to_string(), crate::servers::Change::Link(on));
    }

    fn availability(&self) -> QString {
        QString::from(&crate::servers::availability_json())
    }

    fn share_availability(self: Pin<&mut Self>, text: &QString) -> QString {
        QString::from(&crate::servers::share_availability(&self.qt_thread(), &self.shared(), &text.to_string()))
    }

    fn stop_availability(self: Pin<&mut Self>, text: &QString) -> QString {
        QString::from(&crate::servers::stop_availability(&self.qt_thread(), &self.shared(), &text.to_string()))
    }

    fn availability_ways(&self, text: &QString) -> QString {
        QString::from(&crate::servers::availability_ways(&text.to_string()))
    }

    fn save_availability(self: Pin<&mut Self>, token: &QString, text: &QString) {
        // The configuration is written by the settings' writer, in order with every other
        // setting asked, never on the window's thread (implementer 14's left-over; io-threads #5).
        let (qt, shared) = (self.qt_thread(), self.shared());
        let order = crate::settingswriter::Order { key: AVAILABILITY_SAVE.to_string(), shown: None, value: config::SettingValue::Text(text.to_string()), raw: token.to_string(), access: false };
        shared.settings_writer.ask(order, setting_work(&qt, &shared));
    }

    fn availability_hours(self: Pin<&mut Self>, account: &QString, on: bool) -> QString {
        QString::from(&crate::servers::availability_hours(&self.qt_thread(), &self.shared(), &account.to_string(), on))
    }

    fn who_does_what(&self, from: &QString, child: &QString, mine: bool) -> QString {
        QString::from(&crate::children::who_does_what(&from.to_string(), &child.to_string(), mine))
    }

    fn set_follow_ups(self: Pin<&mut Self>, on: bool) -> QString {
        QString::from(&sioul_core::agendas::set_follow_ups(&config_path(), on).err().unwrap_or_default())
    }

    fn set_rhythm(self: Pin<&mut Self>, kind: &QString, months: i32) -> QString {
        let Some(kind) = sioul_core::holders::Kind::parse(&kind.to_string()) else { return QString::from("") };
        QString::from(&sioul_core::agendas::set_rhythm(&config_path(), kind, u32::try_from(months).ok()).err().unwrap_or_default())
    }

    fn set_agenda_field(self: Pin<&mut Self>, id: &QString, field: &QString, value: &QString) -> QString {
        let was = field.to_string() == "whose" && crate::extensions::another_persons(&id.to_string());
        let problem = crate::agenda::set_field(&id.to_string(), &field.to_string(), &value.to_string());
        if problem.is_empty() {
            // What an agenda is changes what reaches you, what may be written and what holds your time: everything again.
            let (qt, shared) = (self.qt_thread(), self.shared());
            // Whose it is crossing between yours and another person's: an extension's lessons in it rewritten with their mark.
            if field.to_string() == "whose" {
                crate::extensions::whose_changed(&qt, &id.to_string(), was);
            }
            pim::show_pim(&qt, &shared);
            work::show_work(&qt, &shared);
        }
        QString::from(&problem)
    }

    fn set_agendas_compared(self: Pin<&mut Self>, a: &QString, b: &QString, ticked: bool) -> QString {
        let problem = crate::agenda::set_compared(&a.to_string(), &b.to_string(), ticked);
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn answer_conflict(self: Pin<&mut Self>, key: &QString, answer: &QString) -> QString {
        let answered = crate::pim::answer_conflict(&self.qt_thread(), &self.shared(), &key.to_string(), &answer.to_string());
        crate::agenda::show_agenda(&self.qt_thread(), &self.shared());
        QString::from(&answered)
    }

    fn act_off(self: Pin<&mut Self>, token: &QString, act: &QString, json: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (token, act, json) = (token.to_string(), act.to_string(), json.to_string());
        // A file chosen in a dialog, on a thread of its own: a phone's document a cloud's app
        // must fetch first may take a while, and the Porch's acts never wait behind it.
        if CHOSEN_ACTS.contains(&act.as_str()) {
            crate::spawn_named("chosen", move || {
                // An act that breaks is still answered, so that what waits for it never waits for good.
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| chosen_act_made(&qt, &shared, &act, &json))).unwrap_or_else(|_| {
                    let broke = tr().text("task-save-failed-unknown", None);
                    serde_json::json!({ "problem": broke, "said": broke, "error": broke }).to_string()
                });
                let _ = qt.queue(move |mut sioul| sioul.as_mut().acted_off(QString::from(&token), QString::from(&answer)));
            });
            return;
        }
        let queue = shared.mail_acts.clone();
        queue.put(
            "mail-acts",
            Box::new(move || {
                // An act that breaks is still answered, so that what waits for it never waits for good.
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| act_off_made(&qt, &shared, &act, &json))).unwrap_or_else(|_| {
                    let broke = tr().text("task-save-failed-unknown", None);
                    serde_json::json!({ "problem": broke, "said": broke }).to_string()
                });
                let _ = qt.queue(move |mut sioul| sioul.as_mut().acted_off(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn reminder_choices(&self, current: &QString) -> QString {
        QString::from(&crate::remind::choices(&current.to_string()))
    }

    fn own_reminder_choices(&self, current: &QString, leave: bool) -> QString {
        QString::from(&crate::remind::own_choices(&current.to_string(), leave))
    }

    fn set_event_reminder(self: Pin<&mut Self>, key: &QString, value: &QString) -> QString {
        let result = crate::remind::set_event(&self.qt_thread(), &self.shared(), &key.to_string(), &value.to_string());
        QString::from(&result.err().unwrap_or_default())
    }

    fn set_event_busy(self: Pin<&mut Self>, key: &QString, busy: bool, rid: &QString) -> QString {
        QString::from(&pim::set_event_busy(&self.qt_thread(), &self.shared(), &key.to_string(), busy, &rid.to_string()))
    }

    fn move_event(self: Pin<&mut Self>, key: &QString, start: f64, new_start: f64, new_end: f64, only_this: bool) -> QString {
        QString::from(&pim::move_event(&self.qt_thread(), &self.shared(), &key.to_string(), start as i64, new_start as i64, new_end as i64, only_this))
    }

    fn delete_event(self: Pin<&mut Self>, key: &QString, start: f64, only_this: bool) -> QString {
        QString::from(&pim::delete_event(&self.qt_thread(), &self.shared(), &key.to_string(), start as i64, only_this))
    }

    fn completions(&self, typed: &QString) -> QString {
        QString::from(&pim::completions(&typed.to_string()))
    }

    fn guest_completions(&self, typed: &QString) -> QString {
        QString::from(&pim::guest_completions(&typed.to_string()))
    }

    fn invite_said(&self, key: &QString, edit: &QString, calendar: &QString) -> QString {
        QString::from(&pim::invite_said(&key.to_string(), &edit.to_string(), &calendar.to_string()))
    }

    fn status_said(&self, key: &QString, status: &QString) -> QString {
        QString::from(&pim::status_said(&key.to_string(), &status.to_string()))
    }

    fn ask_unreadable(mut self: Pin<&mut Self>, status: &QString) {
        let status = status.to_string();
        self.as_mut().set_unreadable_answer(QString::from(&pim::unreadable_waiting(&status)));
        if !sioul_core::filelock::is_not_written(&status) {
            return;
        }
        let qt = self.qt_thread();
        crate::spawn_named("backend", move || {
            let answer = pim::unreadable_answer(&status);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().set_unreadable_answer(QString::from(&answer)));
        });
    }

    fn set_aside_unreadable(self: Pin<&mut Self>, status: &QString) {
        let (qt, status) = (self.qt_thread(), status.to_string());
        crate::spawn_named("backend", move || set_status(&qt, pim::set_aside_unreadable(&status)));
    }

    fn delete_said(&self, key: &QString, start: f64, only_this: bool) -> QString {
        QString::from(&pim::delete_said(&key.to_string(), start as i64, only_this))
    }

    fn invitation_line(&self, key: &QString) -> QString {
        QString::from(&pim::invitation_line(&key.to_string()))
    }

    fn invitation_act(self: Pin<&mut Self>, key: &QString, act: &QString) -> QString {
        QString::from(&pim::invitation_act(&key.to_string(), &act.to_string()))
    }

    fn answer_invitation(mut self: Pin<&mut Self>, key: &QString, answer: &QString) {
        // Sending waits on the network: on a thread.
        let (qt, shared, key, answer) = (self.qt_thread(), self.shared(), key.to_string(), answer.to_string());
        self.as_mut().set_status(QString::from(&tr().text("invitation-answering", None)));
        crate::spawn_named("backend", move || {
            if let Err(e) = pim::answer(&qt, &shared, &key, &answer) {
                tell(&qt, &shared, e);
            }
        });
    }

    fn history_weeks(&self) -> i32 {
        i32::try_from(load_config().history_weeks.unwrap_or(config::DEFAULT_HISTORY_WEEKS)).unwrap_or(2)
    }

    fn day_start(&self) -> i32 {
        i32::try_from(load_config().agenda.day_start.unwrap_or(7).min(23)).unwrap_or(7)
    }

    fn set_history(mut self: Pin<&mut Self>, weeks: i32) {
        let weeks = u32::try_from(weeks.max(0)).unwrap_or(0);
        let line = match config::set_history(&config_path(), weeks) {
            Ok(()) if weeks == 0 => tr().text("ui-history-everything", None),
            Ok(()) => say("ui-history-set", &[("weeks", weeks.to_string())]),
            Err(e) => e,
        };
        self.as_mut().set_status(QString::from(&line));
        // The watchers fetch now: the older mail comes with this round.
        let (qt, shared) = (self.qt_thread(), self.shared());
        start_watchers(&qt, &shared);
        show(&qt, &shared);
        pim::show_pim(&qt, &shared);
    }

    fn add_dav(mut self: Pin<&mut Self>, address: &QString, url: &QString, login: &QString, password: &QString) {
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        pim::add_account(&self.qt_thread(), &self.shared(), address.to_string(), url.to_string(), login.to_string(), password.to_string());
    }

    fn add_google(mut self: Pin<&mut Self>, address: &QString, client_id: &QString, client_secret: &QString, again: &QString) {
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        let again = Some(again.to_string()).filter(|a| !a.is_empty());
        pim::add_google_account(&self.qt_thread(), &self.shared(), address.to_string(), client_id.to_string(), client_secret.to_string(), again);
    }

    fn cancel_google(self: Pin<&mut Self>) {
        self.shared().oauth_stop.store(true, Ordering::Relaxed);
    }

    fn add_google_mail(mut self: Pin<&mut Self>, address: &QString, client_id: &QString, client_secret: &QString, again: &QString) {
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        let again = Some(again.to_string()).filter(|a| !a.is_empty());
        gmail::add_google_mail(&self.qt_thread(), &self.shared(), address.to_string(), client_id.to_string(), client_secret.to_string(), again);
    }

    fn add_microsoft_mail(mut self: Pin<&mut Self>, address: &QString, kind: &QString, client_id: &QString, tenant: &QString, again: &QString) {
        self.as_mut().set_form_busy(true);
        self.as_mut().set_form_error(QString::default());
        let again = Some(again.to_string()).filter(|a| !a.is_empty());
        outlook::add_microsoft_mail(&self.qt_thread(), &self.shared(), address.to_string(), kind.to_string(), client_id.to_string(), tenant.to_string(), again);
    }

    fn cancel_microsoft(self: Pin<&mut Self>) {
        self.shared().oauth_stop.store(true, Ordering::Relaxed);
    }

    fn answer_microsoft(self: Pin<&mut Self>, yes: bool) {
        if let Some(answer) = self.shared().microsoft_answer.lock().ok().and_then(|mut waiting| waiting.take()) {
            let _ = answer.send(yes);
        }
    }

    fn microsoft_built_in(&self) -> bool {
        sioul_sync::microsoft::built_in().is_some()
    }

    fn microsoft_admin_text(&self, address: &QString, client_id: &QString) -> QString {
        QString::from(&outlook::admin_text_for(&address.to_string(), &client_id.to_string()))
    }

    fn pgp_keys(&self) -> QString {
        QString::from(&crypto::keys_view())
    }

    fn pgp_generate(mut self: Pin<&mut Self>, address: &QString) {
        // Making a key takes a moment (its passphrase is hashed with Argon2): on a thread.
        let (qt, shared, address) = (self.qt_thread(), self.shared(), address.to_string());
        self.as_mut().set_status(QString::from(&tr().text("pgp-making", None)));
        crate::spawn_named("backend", move || {
            let line = crypto::generate(&address).unwrap_or_else(|e| e);
            tell(&qt, &shared, line);
            let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
        });
    }

    fn pgp_export(mut self: Pin<&mut Self>, fingerprint: &QString) {
        let line = match crypto::export(&fingerprint.to_string(), &downloads()) {
            Ok(path) => say("ui-saved", &[("path", path.display().to_string())]),
            Err(e) => e,
        };
        self.as_mut().set_status(QString::from(&line));
    }

    fn pgp_save_revocation(mut self: Pin<&mut Self>, fingerprint: &QString) {
        let line = match sioul_core::pgp::save_revocation(&fingerprint.to_string(), &downloads()) {
            Ok(path) => say("pgp-revocation-saved", &[("path", path.display().to_string())]),
            Err(e) => e,
        };
        self.as_mut().set_status(QString::from(&line));
    }

    fn pgp_remove(mut self: Pin<&mut Self>, fingerprint: &QString) {
        let line = match sioul_core::pgp::remove(&fingerprint.to_string()) {
            Ok(()) => tr().text("pgp-removed", None),
            Err(e) => e,
        };
        self.as_mut().set_status(QString::from(&line));
        self.as_mut().keys_changed();
    }

    fn pgp_lookup(mut self: Pin<&mut Self>, draft: &QString) {
        let (qt, shared, id) = (self.qt_thread(), self.shared(), draft.to_string());
        self.as_mut().set_status(QString::from(&tr().text("pgp-looking", None)));
        crate::spawn_named("backend", move || {
            let Some(draft) = sioul_core::compose::Draft::by_id(&id) else { return };
            tell(&qt, &shared, crypto::lookup(&draft));
            let _ = qt.queue(|mut sioul| sioul.as_mut().keys_changed());
        });
    }

    fn sign_and_send(self: Pin<&mut Self>, id: &QString, pin: &QString) {
        // Signed as last written: after the draft's own writes, on the drafts' line (R11-1).
        ask_draft(&self.qt_thread(), &self.shared(), crate::draftswriter::Order::Sign { id: id.to_string(), pin: crate::draftswriter::Pin(pin.to_string()) });
    }

    fn open_with_security_key(self: Pin<&mut Self>, key: &QString, pin: &QString) {
        securitykey::open_message(&self.qt_thread(), &self.shared(), &key.to_string(), pin.to_string());
    }

    fn security_key_not_now(self: Pin<&mut Self>, context: &QString) {
        securitykey::not_now(&context.to_string());
    }

    fn open_nfc_settings(self: Pin<&mut Self>) {
        securitykey::open_nfc_settings();
    }

    fn let_gnupg_release(self: Pin<&mut Self>) -> QString {
        QString::from(&securitykey::release())
    }

    fn security_keys(&self) -> QString {
        QString::from(&securitykey::known_view())
    }

    fn read_security_key(self: Pin<&mut Self>) {
        securitykey::read_for_setup(&self.qt_thread());
    }

    fn find_security_key_certificate(self: Pin<&mut Self>, ident: &QString) {
        securitykey::look_for_certificate(&self.qt_thread(), &ident.to_string());
    }

    fn import_security_key_certificate(self: Pin<&mut Self>, ident: &QString, url: &QString) {
        // The card asked and the file chosen read (a phone's document copied first) on a thread of its own.
        let (qt, ident, url) = (self.qt_thread(), ident.to_string(), url.to_string());
        crate::spawn_named("chosen", move || securitykey::import_certificate(&qt, &ident, &url));
    }

    fn import_security_key_from_gnupg(self: Pin<&mut Self>, ident: &QString) {
        securitykey::import_from_gnupg(&self.qt_thread(), &ident.to_string());
    }

    fn renew_security_key(self: Pin<&mut Self>, ident: &QString) {
        securitykey::renew(&self.qt_thread(), &ident.to_string());
    }

    fn send_security_key_to_keys_openpgp(self: Pin<&mut Self>, ident: &QString) {
        securitykey::send_to_keys_openpgp(&self.qt_thread(), &ident.to_string());
    }

    fn forget_security_key_pin(mut self: Pin<&mut Self>) {
        let line = securitykey::forget_pin();
        self.as_mut().set_status(QString::from(&line));
        self.as_mut().keys_changed();
    }

    fn stop_using_security_key(self: Pin<&mut Self>, ident: &QString) {
        securitykey::stop_using(&self.qt_thread(), &self.shared(), &ident.to_string());
    }

    fn search_tasks_in_view(self: Pin<&mut Self>, words: &QString) {
        crate::taskhead::search(&self.qt_thread(), &self.shared(), &words.to_string());
    }

    fn set_task_criteria(self: Pin<&mut Self>, criteria: &QString) {
        crate::taskhead::set_criteria(&self.qt_thread(), &self.shared(), &criteria.to_string());
    }

    fn forget_new_tasks(self: Pin<&mut Self>) {
        work::forget_fresh(&self.qt_thread(), &self.shared());
    }

    fn fold_task(self: Pin<&mut Self>, uid: &QString, open: bool) {
        work::fold_task(&self.qt_thread(), &self.shared(), &uid.to_string(), open);
    }

    fn show_tasks_anyway(self: Pin<&mut Self>, on: bool) {
        work::show_anyway(&self.qt_thread(), &self.shared(), on);
    }

    fn task(&self, uid: &QString) -> QString {
        QString::from(&work::task(&self.shared(), &uid.to_string()))
    }

    fn new_task_form(&self, from: &QString, key: &QString, start: f64, list: &QString) -> QString {
        QString::from(&work::new_form(&self.shared(), &from.to_string(), &key.to_string(), start, &list.to_string()))
    }

    fn save_task(self: Pin<&mut Self>, uid: &QString, edit: &QString, list: &QString) -> QString {
        QString::from(&work::save(&self.qt_thread(), &self.shared(), &uid.to_string(), &edit.to_string(), &list.to_string()))
    }

    fn capture(&self, line: &QString) -> QString {
        QString::from(&work::captured(&self.shared(), &line.to_string()))
    }

    fn places_named(&self, word: &QString, event: bool) -> QString {
        QString::from(&work::places_named(&self.shared(), &word.to_string(), event))
    }

    fn add_step(self: Pin<&mut Self>, line: &QString, parent: &QString) -> QString {
        QString::from(&work::add_step(&self.qt_thread(), &self.shared(), &line.to_string(), &parent.to_string()))
    }

    fn set_task_status(mut self: Pin<&mut Self>, uid: &QString, status: &QString) -> QString {
        // Another tick of this task still on its way: said, never dropped in silence (review F2).
        if !crate::taskwrites::status(&self.qt_thread(), &self.shared(), &uid.to_string(), &status.to_string()) {
            let line = tr().text("task-status-waits", None);
            self.as_mut().set_status(QString::from(&line));
            return QString::from(&line);
        }
        QString::default()
    }

    fn templates(&self, typed: &QString) -> QString {
        QString::from(&work::templates_offered(&self.shared(), &typed.to_string()))
    }

    fn take_routine(self: Pin<&mut Self>, id: &QString) {
        work::take_routine(&self.qt_thread(), &self.shared(), &id.to_string());
    }

    fn run_preview(&self, uid: &QString, by: &QString) -> QString {
        QString::from(&work::run_preview(&uid.to_string(), &by.to_string()))
    }

    fn spread_routines(self: Pin<&mut Self>) {
        work::spread_routines(&self.qt_thread(), &self.shared());
    }

    fn make_bins(self: Pin<&mut Self>, form: &QString) -> QString {
        QString::from(&work::make_bins(&self.qt_thread(), &self.shared(), &form.to_string()))
    }

    fn set_task_turn(self: Pin<&mut Self>, uid: &QString, what: &QString, value: &QString) {
        crate::taskwrites::turn(&self.qt_thread(), &self.shared(), &uid.to_string(), &what.to_string(), &value.to_string());
    }

    fn save_task_apart(self: Pin<&mut Self>, uid: &QString, edit: &QString) {
        crate::taskwrites::save(&self.qt_thread(), &self.shared(), &uid.to_string(), &edit.to_string());
    }

    fn task_dates_refusal(&self, start: &QString, due: &QString) -> QString {
        QString::from(&sioul_core::tasks::dates_refusal(&start.to_string(), &due.to_string()).map(|word| tr().text(word, None)).unwrap_or_default())
    }

    fn make_task(self: Pin<&mut Self>, edit: &QString, list: &QString) -> QString {
        let (edit, list) = (edit.to_string(), list.to_string());
        // The form alone checked here; its list, scanned from the folders, on the task's line (review 10 R10-12).
        let refused = serde_json::from_str::<sioul_core::tasks::TaskEdit>(&edit).map_err(|e| e.to_string()).and_then(|read| work::form_refusal(&read));
        let answer = match refused {
            Err(error) => serde_json::json!({ "error": error }),
            Ok(()) => {
                let uid = sioul_core::vdir::new_name();
                crate::taskwrites::make(&self.qt_thread(), &self.shared(), &uid, &edit, &list);
                serde_json::json!({ "uid": uid })
            }
        };
        QString::from(&answer.to_string())
    }

    fn retry_task_save(self: Pin<&mut Self>, uid: &QString) {
        crate::taskwrites::retry(&self.shared().task_writes, &uid.to_string());
    }

    fn set_aside_task_save(self: Pin<&mut Self>, uid: &QString) {
        crate::taskwrites::set_aside(&self.shared().task_writes, &uid.to_string());
    }

    fn set_felt(self: Pin<&mut Self>, uid: &QString, felt: &QString) -> QString {
        QString::from(&work::set_felt(&self.qt_thread(), &self.shared(), &uid.to_string(), &felt.to_string()))
    }

    fn prepare_supplies_as(self: Pin<&mut Self>, order: &QString) -> QString {
        QString::from(&work::prepare_supplies_as(&self.qt_thread(), &self.shared(), &order.to_string()))
    }

    fn prepare_supplies(self: Pin<&mut Self>, uris: &QString, what: &QString) -> QString {
        QString::from(&work::prepare_supplies(&self.qt_thread(), &self.shared(), &uris.to_string(), &what.to_string()))
    }

    fn pay_typed(&self, text: &QString) -> QString {
        QString::from(&sioul_core::pay::parse(&text.to_string()).map(|pay| json(&pay)).unwrap_or_default())
    }

    fn pay_text(&self, pay: &QString) -> QString {
        QString::from(&serde_json::from_str::<sioul_core::pay::Pay>(&pay.to_string()).map(|pay| pay.text(tr())).unwrap_or_default())
    }

    fn tick_need(self: Pin<&mut Self>, uid: &QString, name: &QString, on: bool) -> QString {
        QString::from(&work::tick_need(&self.qt_thread(), &self.shared(), &uid.to_string(), &name.to_string(), on))
    }

    fn set_waits(self: Pin<&mut Self>, uid: &QString, other: &QString, wait: bool, gap_minutes: i32, gap_months: i32, at_most_minutes: i32, at_end: &QString) -> QString {
        let (uid, other) = (uid.to_string(), other.to_string());
        // A loop of waits refused at once, from the tasks in memory; the rest (the lists, the
        // files, the write) on the task's line, off the window's thread (review 9 R9-11), what
        // fails said under its title as any of its writes.
        if let Some(refused) = work::wait_refused(&self.shared(), &uid, &other, wait) {
            return QString::from(&refused);
        }
        crate::taskwrites::waits(&self.qt_thread(), &self.shared(), &uid, &other, wait, false, i64::from(gap_minutes), u32::try_from(gap_months).unwrap_or(0), i64::from(at_most_minutes), &at_end.to_string());
        QString::default()
    }

    fn set_frees(self: Pin<&mut Self>, uid: &QString, other: &QString, frees: bool, gap_minutes: i32, gap_months: i32, at_most_minutes: i32, at_end: &QString) -> QString {
        let (uid, other) = (uid.to_string(), other.to_string());
        // `other` waits for `uid`: refused at once from memory when it can be; the rest on `uid`'s
        // own line, the card that asked, so that a refusal shows under it (review 10 R10-8).
        if let Some(refused) = work::wait_refused(&self.shared(), &other, &uid, frees) {
            return QString::from(&refused);
        }
        crate::taskwrites::waits(&self.qt_thread(), &self.shared(), &uid, &other, frees, true, i64::from(gap_minutes), u32::try_from(gap_months).unwrap_or(0), i64::from(at_most_minutes), &at_end.to_string());
        QString::default()
    }

    fn not_now(self: Pin<&mut Self>, uid: &QString) {
        let (qt, shared, uid) = (self.qt_thread(), self.shared(), uid.to_string());
        // Today's file read and written on a thread of its own, never the window's (review 32 R32-6).
        crate::spawn_named("backend", move || work::not_now(&qt, &shared, &uid));
    }

    fn not_today(self: Pin<&mut Self>, uid: &QString) {
        let (qt, shared, uid) = (self.qt_thread(), self.shared(), uid.to_string());
        // Today's file read and written on a thread of its own, never the window's (review 32 R32-6).
        crate::spawn_named("backend", move || work::not_today(&qt, &shared, &uid));
    }

    fn not_now_until(self: Pin<&mut Self>, uid: &QString, until: &QString) {
        let (qt, shared, uid, until) = (self.qt_thread(), self.shared(), uid.to_string(), until.to_string());
        // Today's file read and written on a thread of its own, never the window's.
        crate::spawn_named("backend", move || work::not_now_until(&qt, &shared, &uid, &until));
    }

    fn later_choices(&self) -> QString {
        QString::from(&work::later_choices())
    }

    fn correct_done(self: Pin<&mut Self>, uid: &QString, minutes: i32, did: &QString) {
        let (qt, shared, uid, did) = (self.qt_thread(), self.shared(), uid.to_string(), did.to_string());
        let minutes = u32::try_from(minutes.clamp(0, 1440)).unwrap_or(0);
        // The time record read and written on a thread of its own, never the window's.
        crate::spawn_named("backend", move || work::correct_done(&qt, &shared, &uid, minutes, &did));
    }

    fn resume_now(self: Pin<&mut Self>, uid: &QString) {
        let (qt, shared, uid) = (self.qt_thread(), self.shared(), uid.to_string());
        // Today's file read and written on a thread of its own, never the window's.
        crate::spawn_named("backend", move || work::resume_now(&qt, &shared, &uid));
    }

    fn plan_again(self: Pin<&mut Self>) {
        work::plan_again(&self.qt_thread(), &self.shared());
    }

    fn move_in_day(self: Pin<&mut Self>, uid: &QString, to: &QString) {
        let (qt, shared, uid, to) = (self.qt_thread(), self.shared(), uid.to_string(), to.to_string());
        // The plan is made twice: on a thread of its own, never the window's.
        crate::spawn_named("backend", move || work::put_in_day(&qt, &shared, &uid, &to));
    }

    fn set_weather(self: Pin<&mut Self>, weather: &QString) {
        work::set_weather(&self.qt_thread(), &self.shared(), &weather.to_string());
        // The morning's weather, kept with the day's reviews.
        crate::reviews::weather_said(sioul_core::today::Weather::parse(&weather.to_string()));
    }

    fn set_task_at(self: Pin<&mut Self>, uid: &QString, at: &QString) -> QString {
        QString::from(&work::set_at(&self.qt_thread(), &self.shared(), &uid.to_string(), &at.to_string(), 0))
    }

    fn pin_task(self: Pin<&mut Self>, uid: &QString, at: &QString, minutes: i32) -> QString {
        QString::from(&work::set_at(&self.qt_thread(), &self.shared(), &uid.to_string(), &at.to_string(), u32::try_from(minutes).unwrap_or(0)))
    }

    fn delete_task(self: Pin<&mut Self>, uid: &QString) {
        work::delete(&self.qt_thread(), &self.shared(), &uid.to_string());
    }

    fn search_tasks(&self, query: &QString, except: &QString) -> QString {
        QString::from(&work::search(&self.shared(), &query.to_string(), &except.to_string()))
    }

    fn focus_start(self: Pin<&mut Self>, uid: &QString, minutes: i32) -> QString {
        QString::from(&work::focus_start(&self.qt_thread(), &self.shared(), &uid.to_string(), minutes))
    }

    fn focus_pause(self: Pin<&mut Self>) {
        work::focus_pause(&self.qt_thread(), &self.shared());
    }

    fn focus_extend(self: Pin<&mut Self>, minutes: i32) {
        work::focus_extend(&self.qt_thread(), &self.shared(), minutes);
    }

    fn focus_stop(self: Pin<&mut Self>, done: bool, note: &QString, did: &QString) -> QString {
        QString::from(&work::focus_stop(&self.qt_thread(), &self.shared(), done, &note.to_string(), &did.to_string()))
    }

    fn say_round(self: Pin<&mut Self>, task: &QString, start: i64, did: &QString) {
        work::say_round(&self.qt_thread(), &self.shared(), &task.to_string(), start, &did.to_string());
    }

    fn leave_round(self: Pin<&mut Self>, task: &QString, start: i64, note: &QString, did: &QString) {
        work::leave_round(&self.qt_thread(), &self.shared(), &task.to_string(), start, &note.to_string(), &did.to_string());
    }

    fn focus_background(self: Pin<&mut Self>, uid: &QString, minutes: i32, at: &QString, line: &QString) -> QString {
        QString::from(&work::focus_background(&self.qt_thread(), &self.shared(), &uid.to_string(), minutes, &at.to_string(), &line.to_string()))
    }

    fn focus_back(self: Pin<&mut Self>, uid: &QString) -> QString {
        QString::from(&work::focus_back(&self.qt_thread(), &self.shared(), &uid.to_string()))
    }

    fn focus_more(self: Pin<&mut Self>, uid: &QString, minutes: i32) {
        work::focus_more(&self.qt_thread(), &self.shared(), &uid.to_string(), minutes);
    }

    fn focus_meanwhile(&self, minutes: i32) -> QString {
        QString::from(&work::focus_meanwhile(minutes))
    }

    fn search_notes(self: Pin<&mut Self>, query: &QString) {
        crate::notesview::search(&self.qt_thread(), &self.shared(), &query.to_string());
    }

    fn day_write(self: Pin<&mut Self>, order: &QString) {
        crate::daypage::write(&self.qt_thread(), &self.shared(), &order.to_string());
    }

    fn search_note_texts(self: Pin<&mut Self>) {
        crate::notesview::search_texts(&self.qt_thread(), &self.shared());
    }

    fn note_outline(&self, path: &QString, text: &QString) -> QString {
        QString::from(&crate::notesview::outline_json(&self.shared(), &path.to_string(), &text.to_string()))
    }

    fn note(&self, path: &QString) -> QString {
        QString::from(&work::note(&self.shared(), &path.to_string()))
    }

    fn note_stamp(&self, path: &QString) -> QString {
        QString::from(&work::note_stamp(&path.to_string()))
    }

    fn save_note(self: Pin<&mut Self>, path: &QString, text: &QString, stamp: &QString) -> QString {
        QString::from(&work::save_note(&self.qt_thread(), &self.shared(), &path.to_string(), &text.to_string(), &stamp.to_string()))
    }

    fn tick_note(self: Pin<&mut Self>, path: &QString, line: i32, state: &QString, stamp: &QString) -> QString {
        let Ok(line) = usize::try_from(line) else { return QString::from(&serde_json::json!({ "problem": tr().text("note-tick-changed", None), "stamp": "" }).to_string()) };
        QString::from(&work::tick_note(&self.qt_thread(), &self.shared(), &path.to_string(), line, &state.to_string(), &stamp.to_string()))
    }

    fn pin_list(&self, key: &QString) -> bool {
        crate::listcard::pin(&key.to_string())
    }

    fn create_note(self: Pin<&mut Self>, title: &QString, links: &QString) -> QString {
        QString::from(&work::create_note(&self.qt_thread(), &self.shared(), &title.to_string(), &links.to_string()))
    }

    fn make_note(self: Pin<&mut Self>, token: &QString, folder: &QString, title: &QString, links: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (token, folder, title, links) = (token.to_string(), folder.to_string(), title.to_string(), links.to_string());
        crate::spawn_named("note-made", move || {
            let (path, lines) = work::make_note(&qt, &shared, &folder, &title, &links);
            let _ = qt.queue(move |mut sioul| {
                for line in lines.into_iter().filter(|line| !line.is_empty()) {
                    sioul.as_mut().set_status(QString::from(&line));
                }
                sioul.as_mut().note_made(QString::from(&token), QString::from(&path));
            });
        });
    }

    fn related(&self, uri: &QString) -> QString {
        // The tie index of a new reading, made on a worker thread: the lists ask again once it is.
        let qt = self.qt_thread();
        let told = move || {
            let _ = qt.queue(|mut sioul| sioul.as_mut().ties_read());
        };
        QString::from(&work::related(&self.shared(), &uri.to_string(), told))
    }

    fn link_target(&self, source: &QString, href: &QString) -> QString {
        QString::from(&work::link_target(&self.shared(), &source.to_string(), &href.to_string()))
    }

    fn ask_chain(&self, uri: &QString, opened: &QString, phone: bool) {
        work::ask_chain(&self.qt_thread(), &self.shared(), uri.to_string(), opened.to_string(), phone);
    }

    fn link_things(mut self: Pin<&mut Self>, from: &QString, to: &QString) -> QString {
        let line = work::link(&self.qt_thread(), &self.shared(), &from.to_string(), &to.to_string());
        self.as_mut().set_status(QString::from(&line));
        QString::from(&line)
    }

    fn unlink_things(mut self: Pin<&mut Self>, from: &QString, to: &QString) -> QString {
        let line = work::unlink(&self.qt_thread(), &self.shared(), &from.to_string(), &to.to_string());
        self.as_mut().set_status(QString::from(&line));
        QString::from(&line)
    }

    fn set_tag_look(mut self: Pin<&mut Self>, kind: &QString, name: &QString, icon: &QString, colour: &QString) -> QString {
        let said = |text: String| (!text.trim().is_empty()).then_some(text);
        let look = sioul_core::looks::TagLook { icon: said(icon.to_string()), colour: said(colour.to_string()) };
        match sioul_core::looks::set(&config_path(), &kind.to_string(), &name.to_string(), &look) {
            Ok(()) => {
                self.as_mut().set_tag_looks(QString::from(&tag_looks_json()));
                QString::default()
            }
            Err(e) => QString::from(&e),
        }
    }

    fn icon_search(&self, query: &QString) -> QString {
        let found: Vec<serde_json::Value> = sioul_core::looks::search_icons(&query.to_string(), 120).into_iter().map(|i| serde_json::json!({ "name": i.name, "folder": i.folder, "coloured": i.coloured })).collect();
        QString::from(&serde_json::Value::Array(found).to_string())
    }

    fn tags_in_use(&self, kind: &QString) -> QString {
        QString::from(&work::tags_in_use(&self.shared(), &kind.to_string()))
    }

    fn thing_kinds(&self) -> QString {
        let kinds: Vec<&str> = sioul_core::links::object_kinds().map(sioul_core::chain::kind_id).collect();
        QString::from(&json(&kinds))
    }

    fn search_things(&self, query: &QString, kind: &QString, from: &QString) -> QString {
        QString::from(&work::search_things(&self.shared(), &query.to_string(), &kind.to_string(), &from.to_string()))
    }

    fn make_event(&self, token: &QString, edit: &QString, calendar: &QString, orders: &QString, ties: &QString) {
        crate::eventwrites::make(&self.qt_thread(), &self.shared(), token.to_string(), edit.to_string(), calendar.to_string(), orders.to_string(), ties.to_string());
    }

    fn change_thing(&self, token: &QString, kind: &QString, id: &QString, field: &QString, value: &QString, read: &QString) {
        crate::things::change(&self.qt_thread(), &self.shared(), token.to_string(), kind.to_string(), id.to_string(), field.to_string(), value.to_string(), read.to_string());
    }

    fn add_to_contact(&self, token: &QString, id: &QString, field: &QString, value: &QString) {
        crate::things::add_line(&self.qt_thread(), &self.shared(), token.to_string(), id.to_string(), field.to_string(), value.to_string());
    }

    fn make_thing(&self, token: &QString, kind: &QString, edit: &QString, ties: &QString) {
        crate::things::make(&self.qt_thread(), &self.shared(), token.to_string(), kind.to_string(), edit.to_string(), ties.to_string());
    }

    fn remove_thing(&self, token: &QString, kind: &QString, id: &QString) {
        crate::things::remove(&self.qt_thread(), &self.shared(), token.to_string(), kind.to_string(), id.to_string());
    }

    fn change_row(&self, token: &QString, id: &QString, fields: &QString, count: &QString) {
        crate::things::change_row(&self.qt_thread(), &self.shared(), token.to_string(), id.to_string(), fields.to_string(), count.to_string());
    }

    fn take_row_back(&self, done: &QString) {
        crate::things::take_row_back(&self.qt_thread(), &self.shared(), &done.to_string());
    }

    fn thing_line(&self, kind: &QString, line: &QString) -> QString {
        QString::from(&crate::things::line_read(&kind.to_string(), &line.to_string()))
    }

    fn ask_appointments(&self, query: &QString, from: &QString) {
        work::ask_appointments(&self.qt_thread(), &self.shared(), query.to_string(), from.to_string());
    }

    fn uri_of(&self, kind: &QString, id: &QString) -> QString {
        QString::from(&work::uri_of(&kind.to_string(), &id.to_string()))
    }

    fn is_program(&self, name: &QString) -> bool {
        crate::attachments::kept_closed(&name.to_string(), crate::attachments::phone())
    }

    fn chosen_name(&self, url: &QString) -> QString {
        QString::from(&crate::chosen::shown_name(&url.to_string()))
    }

    fn first_frame(&self) {
        crate::timing("the first frame drawn");
        // On every system, timed or not (docs/building.md, "Timing lines").
        eprintln!("sioul-perf: the first frame drawn {} ms after the start", crate::since_start().as_millis());
        // The views' jobs held for it (`start`), now.
        start_jobs(&self.qt_thread(), &self.shared());
    }

    fn mark(&self, what: &QString) {
        crate::timing(&what.to_string());
    }

    fn shown(&self, what: &QString) {
        if let Some(view) = crate::perf::View::from_word(&what.to_string()) {
            crate::perf::drawn(&self.shared().start, view);
        }
    }

    fn phone_accounts(&self) -> bool {
        cfg!(target_os = "android")
    }

    fn choose_phone_account(self: Pin<&mut Self>) {
        #[cfg(target_os = "android")]
        {
            if let Ok(mut waiting) = PHONE_CHOOSER.lock() {
                *waiting = Some(self.qt_thread());
            }
            // SAFETY: android/main.cpp's, called on Qt's thread; it answers through
            // `sioul_android_account_chosen`, on whatever thread Android gives.
            unsafe { sioul_android_choose_account() };
        }
        // No chooser on this system: answered at once, none chosen.
        #[cfg(not(target_os = "android"))]
        self.phone_account_chosen(QString::default(), QString::default());
    }

    fn budget_detail(&self, id: &QString, anchor: &QString, step: &QString) -> QString {
        QString::from(&budget_detail_view(&id.to_string(), &anchor.to_string(), &step.to_string()))
    }

    fn keep_folder(self: Pin<&mut Self>, account: &QString, folder: &QString, kept: bool) -> QString {
        let (id, folder) = (account.to_string(), folder.to_string());
        // The folder kept or set aside, over the list as the configuration holds it
        // now, read and written under its lock, which the sharing takes too.
        let path = config_path();
        let changed = sioul_core::filelock::with_lock(&path, || {
            let config = config::Config::load(&path)?;
            let Some(account) = config.account(&id).cloned() else { return Ok(None) };
            let mut skipped = account.skip_folders.clone();
            skipped.retain(|f| f != &folder);
            if !kept {
                skipped.push(folder.clone());
            }
            config::set_value(&path, &format!("account.{id}.skip_folders"), &config::SettingValue::Texts(skipped)).map(|()| Some(account))
        });
        let account = match changed {
            Ok(Some(account)) => account,
            Ok(None) => return QString::default(),
            Err(e) => return QString::from(&e),
        };
        let (qt, shared) = (self.qt_thread(), self.shared());
        crate::spawn_named("backend", move || {
            if !kept && let Err(e) = sioul_sync::mailbox::forget_folder(&account, &folder) {
                set_status(&qt, e.sentence(tr(), &account.id));
            }
            if let Some(control) = shared.watchers.lock().ok().and_then(|w| w.get(&account.id).cloned()) {
                control.nudge();
            }
            mail::show_mail(&qt, &shared);
        });
        QString::default()
    }

    fn create_folder(self: Pin<&mut Self>, account: &QString, name: &QString, into: &QString) {
        let (id, name, into) = (account.to_string(), name.to_string(), into.to_string());
        let (qt, shared) = (self.qt_thread(), self.shared());
        crate::spawn_named("backend", move || {
            let Some(account) = load_config().account(&id).cloned() else { return };
            let made = sioul_sync::secret::password(&account).and_then(|p| sioul_sync::mailbox::create_folder(&account, &p, &name, &into));
            match made {
                Ok(()) => tell(&qt, &shared, say("folder-made", &[("name", name.clone())])),
                Err(e) => tell(&qt, &shared, e.sentence(tr(), &account.id)),
            }
            mail::show_mail(&qt, &shared);
        });
    }

    fn rename_mail_folder(self: Pin<&mut Self>, account: &QString, folder: &QString, value: &QString, moving: bool) {
        mail::rename_folder(&self.qt_thread(), &self.shared(), &account.to_string(), &folder.to_string(), &value.to_string(), moving);
    }

    // A folder and what it holds (question 22 of the views' redesign, 22 December 2026): its
    // messages, and those of the folders inside it, to the address's trash on the server, then
    // the folders deleted; asked once in the window first.
    fn delete_folder(self: Pin<&mut Self>, account: &QString, folder: &QString) {
        let (id, folder) = (account.to_string(), folder.to_string());
        let (qt, shared) = (self.qt_thread(), self.shared());
        crate::spawn_named("backend", move || {
            let Some(account) = load_config().account(&id).cloned() else { return };
            // Its name as you read it, before the list kept here goes without it (review-1 M5).
            let display = sioul_sync::mailbox::folders(&account.id).into_iter().find(|f| f.name == folder).map_or_else(|| folder.clone(), |f| f.display);
            let (done, outcome) = match sioul_sync::secret::password(&account) {
                Ok(p) => sioul_sync::mailbox::delete_folder_with_all(&account, &p, &folder),
                Err(e) => (sioul_sync::mailbox::Emptied::default(), Err(e)),
            };
            tell(&qt, &shared, folder_deleted_said(&done, outcome.err().map(|e| e.sentence(tr(), &account.id)), display, &folder));
            mail::show_mail(&qt, &shared);
        });
    }

    fn trash_note(self: Pin<&mut Self>, path: &QString) -> QString {
        QString::from(&work::trash_note(&self.qt_thread(), &self.shared(), &path.to_string()))
    }

    fn rename_note(self: Pin<&mut Self>, path: &QString, name: &QString) -> QString {
        QString::from(&work::rename_note(&self.qt_thread(), &self.shared(), &path.to_string(), &name.to_string()))
    }

    fn create_note_in(self: Pin<&mut Self>, folder: &QString, title: &QString) -> QString {
        QString::from(&work::create_note_in(&self.qt_thread(), &self.shared(), &folder.to_string(), &title.to_string()))
    }

    fn make_folder(self: Pin<&mut Self>, parent: &QString, name: &QString) -> QString {
        QString::from(&work::make_folder(&self.qt_thread(), &self.shared(), &parent.to_string(), &name.to_string()))
    }

    fn rename_folder(self: Pin<&mut Self>, path: &QString, name: &QString) -> QString {
        QString::from(&work::rename_folder(&self.qt_thread(), &self.shared(), &path.to_string(), &name.to_string()))
    }

    fn remove_folder(self: Pin<&mut Self>, path: &QString) -> QString {
        work::remove_folder(&self.qt_thread(), &self.shared(), &path.to_string());
        QString::default()
    }

    fn move_in_notes(self: Pin<&mut Self>, path: &QString, into: &QString, folder: bool) {
        work::move_in_notes(&self.qt_thread(), &self.shared(), &path.to_string(), &into.to_string(), folder);
    }

    fn set_project_state(self: Pin<&mut Self>, id: &QString, state: &QString, tasks: &QString) -> QString {
        QString::from(&crate::projects::set_state(&self.qt_thread(), &self.shared(), &id.to_string(), &state.to_string(), &tasks.to_string()))
    }

    fn letters(&self) -> QString {
        QString::from(&crate::letters::view_hiding(&crate::mail::hidden_later(&self.shared())))
    }

    fn set_letter_tags(self: Pin<&mut Self>, id: &QString, tags: &QString) -> QString {
        QString::from(&crate::letters::set_tags(&id.to_string(), &tags.to_string()))
    }

    fn letter_move(self: Pin<&mut Self>, id: &QString, state: &QString, folder: &QString) -> QString {
        QString::from(&crate::letters::move_to(&self.qt_thread(), &self.shared(), &id.to_string(), &state.to_string(), &folder.to_string()))
    }

    fn letter_new_folder(self: Pin<&mut Self>, state: &QString, folder: &QString) -> QString {
        QString::from(&crate::letters::new_folder(&self.qt_thread(), &self.shared(), &state.to_string(), &folder.to_string()))
    }

    fn letter_move_folder(self: Pin<&mut Self>, state: &QString, from: &QString, to: &QString) {
        crate::letters::move_folder(&self.qt_thread(), &self.shared(), &state.to_string(), &from.to_string(), &to.to_string());
    }

    fn letter_delete_folder(self: Pin<&mut Self>, state: &QString, folder: &QString) {
        crate::letters::delete_folder(&self.qt_thread(), &self.shared(), &state.to_string(), &folder.to_string());
    }

    fn letter_fields(&self, source: &QString) -> QString {
        QString::from(&crate::writing::fields(&source.to_string()))
    }

    fn letter_compose(&self, before: &QString, form: &QString, body: &QString) -> QString {
        QString::from(&crate::writing::compose(&before.to_string(), &form.to_string(), &body.to_string()))
    }

    fn letter_detach(self: Pin<&mut Self>, id: &QString, source: &QString, file: &QString) -> QString {
        QString::from(&crate::writing::detach(&id.to_string(), &source.to_string(), &file.to_string()))
    }

    fn letter_copy_attachments(self: Pin<&mut Self>, from: &QString, id: &QString, source: &QString) -> QString {
        QString::from(&crate::writing::copy_attachments(&from.to_string(), &id.to_string(), &source.to_string()))
    }

    fn letter_open(&self, id: &QString) -> QString {
        QString::from(&crate::writing::open(&id.to_string()))
    }

    fn letter_save(self: Pin<&mut Self>, id: &QString, source: &QString, folder: &QString, stamp: &QString) -> QString {
        QString::from(&crate::writing::save(&id.to_string(), &source.to_string(), &folder.to_string(), &stamp.to_string()))
    }

    fn letter_name_after(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::writing::name_after(&id.to_string()))
    }

    fn letter_mark_sent(self: Pin<&mut Self>, id: &QString, day: &QString, how: &QString, tracking: &QString) -> QString {
        QString::from(&crate::writing::mark_sent(&id.to_string(), &day.to_string(), &how.to_string(), &tracking.to_string()))
    }

    fn letter_back_to_draft(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::writing::back_to_draft(&id.to_string()))
    }

    fn letter_recipients(&self, query: &QString) -> QString {
        QString::from(&crate::writing::recipients(&query.to_string()))
    }

    fn letter_usual(&self, format: &QString) -> QString {
        QString::from(&crate::writing::usual(&format.to_string()))
    }

    fn letter_la_poste(&self) -> QString {
        QString::from(crate::writing::LA_POSTE_ONLINE)
    }

    fn letters_folder(&self) -> QString {
        QString::from(&crate::letters::folder())
    }

    fn download_hold(&self, asked: &QString) -> QString {
        QString::from(&crate::downloads::hold(&asked.to_string()))
    }

    fn download_offer(&self, asked: &QString) -> QString {
        QString::from(&crate::downloads::offer(&asked.to_string()))
    }

    fn download_room(&self, hold: &QString) -> f64 {
        crate::downloads::room(&hold.to_string())
    }

    fn download_start(self: Pin<&mut Self>, asked: &QString) -> QString {
        QString::from(&crate::downloads::start(&self.qt_thread(), &self.shared(), &asked.to_string()))
    }

    fn download_done(self: Pin<&mut Self>, asked: &QString) {
        crate::downloads::done(&self.qt_thread(), &self.shared(), &asked.to_string());
    }

    fn download_failed(self: Pin<&mut Self>, asked: &QString) {
        crate::downloads::failed(&self.qt_thread(), &self.shared(), &asked.to_string());
    }

    fn download_drop(&self, asked: &QString) {
        crate::downloads::drop_held(&asked.to_string());
    }

    fn download_said(self: Pin<&mut Self>, what: &QString, asked: &QString) {
        crate::downloads::said(&self.qt_thread(), &self.shared(), &what.to_string(), &asked.to_string());
    }

    fn download_opened(&self, address: &QString) -> QString {
        QString::from(&crate::downloads::opened(&address.to_string()))
    }

    fn letters_link(mut self: Pin<&mut Self>, files: &QString) -> QString {
        let (said, add) = crate::letters::link(&files.to_string());
        self.as_mut().letters_changed();
        QString::from(&serde_json::json!({ "said": said, "add": add }).to_string())
    }

    fn bank(&self) -> QString {
        QString::from(&crate::bank::view())
    }

    fn save_bank_account(self: Pin<&mut Self>, id: &QString, edit: &QString) -> QString {
        let problem = crate::bank::save_account(&id.to_string(), &edit.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn remove_bank_account(self: Pin<&mut Self>, id: &QString) -> QString {
        let problem = crate::bank::remove_account(&id.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn place_movement(self: Pin<&mut Self>, account: &QString, movement: &QString, choice: &QString) -> QString {
        let answer = crate::payments::place(&account.to_string(), &movement.to_string(), &choice.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&answer)
    }

    fn payment_from(&self, kind: &QString, key: &QString, trust: &QString) -> QString {
        QString::from(&crate::payments::from(&kind.to_string(), &key.to_string(), &trust.to_string()))
    }

    fn decide_payee(self: Pin<&mut Self>, payee: &QString, budget: &QString, way: &QString, next: bool) -> QString {
        let said = crate::payments::decide(&payee.to_string(), &budget.to_string(), &way.to_string(), next);
        show(&self.qt_thread(), &self.shared());
        QString::from(&said)
    }

    fn move_movement(self: Pin<&mut Self>, key: &QString, choice: &QString, parts: &QString) -> QString {
        let answer = crate::payments::move_movement(&key.to_string(), &choice.to_string(), &parts.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&answer)
    }

    fn not_same_movement(self: Pin<&mut Self>, key: &QString, source: &QString) -> QString {
        let problem = crate::payments::not_same(&key.to_string(), &source.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn same_candidates(&self, key: &QString) -> QString {
        QString::from(&crate::payments::same_candidates(&key.to_string()))
    }

    fn same_movement(self: Pin<&mut Self>, key: &QString, other: &QString) -> QString {
        let problem = crate::payments::same(&key.to_string(), &other.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn movements(&self, asked: &QString) -> QString {
        QString::from(&crate::ledger::movements(&self.shared().hours, &asked.to_string()))
    }

    fn movement_detail(&self, address: &QString) -> QString {
        QString::from(&crate::ledger::movement(&address.to_string()))
    }

    fn remove_movement(self: Pin<&mut Self>, address: &QString) -> QString {
        QString::from(&crate::ledger::remove(&self.qt_thread(), &self.shared(), &address.to_string()))
    }

    fn put_back_movement(self: Pin<&mut Self>, address: &QString) -> QString {
        QString::from(&crate::ledger::put_back(&self.qt_thread(), &self.shared(), &address.to_string()))
    }

    fn ask_money_mail(&self, asked: &QString) {
        crate::ledger::ask_mail(&self.shared().hours, &self.qt_thread(), asked.to_string());
    }

    fn not_a_payment(self: Pin<&mut Self>, named: &QString) -> QString {
        QString::from(&crate::ledger::not_a_payment(&self.qt_thread(), &self.shared(), &named.to_string()))
    }

    fn count_again(self: Pin<&mut Self>, named: &QString) -> QString {
        QString::from(&crate::ledger::count_again(&self.qt_thread(), &self.shared(), &named.to_string()))
    }

    fn mail_candidates(&self, day: &QString, cents: i64) -> QString {
        QString::from(&crate::ledger::mail_candidates(&day.to_string(), cents))
    }

    fn mail_same(self: Pin<&mut Self>, key: &QString, movement: &QString) -> QString {
        QString::from(&crate::ledger::mail_same(&self.qt_thread(), &self.shared(), &key.to_string(), &movement.to_string()))
    }

    fn mail_not_same(self: Pin<&mut Self>, named: &QString) -> QString {
        QString::from(&crate::ledger::mail_not_same(&self.qt_thread(), &self.shared(), &named.to_string()))
    }

    fn declaration(&self, budget: &QString, anchor: &QString) -> QString {
        QString::from(&crate::ledger::declaration(&budget.to_string(), &anchor.to_string()))
    }

    fn save_receipts(&self, budget: &QString, anchor: &QString, folder: &QString) -> QString {
        QString::from(&crate::ledger::save_receipts(&budget.to_string(), &anchor.to_string(), &folder.to_string()))
    }

    fn tick_budget_areas(self: Pin<&mut Self>, areas: &QString) {
        // What now is for as kept (`nowkept`): never made on the window's thread.
        let (areas, stamp) = (areas.to_string(), sioul_core::zone::now().timestamp().as_second());
        let (qt, shared) = (self.qt_thread(), self.shared());
        crate::nowkept::with_mode(&self.shared(), move |mode| {
            crate::payments::tick_areas(&areas, mode, stamp);
            show(&qt, &shared);
        });
    }

    fn budget_areas_as_hours(self: Pin<&mut Self>) {
        crate::payments::areas_as_hours();
        show(&self.qt_thread(), &self.shared());
    }

    fn save_bank_rule(self: Pin<&mut Self>, rule: &QString, edit: &QString) -> QString {
        let problem = crate::bank::save_rule(&rule.to_string(), &edit.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn remove_bank_rule(self: Pin<&mut Self>, rule: &QString) -> QString {
        let problem = crate::bank::remove_rule(&rule.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn save_reserve(self: Pin<&mut Self>, id: &QString, edit: &QString) -> QString {
        let problem = crate::bank::save_reserve(&id.to_string(), &edit.to_string());
        show(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn contracts(&self) -> QString {
        QString::from(&crate::contracts::view())
    }

    fn save_contract(self: Pin<&mut Self>, id: &QString, edit: &QString) -> QString {
        let (id, edit) = (id.to_string(), edit.to_string());
        match crate::contracts::save_made(&id, &edit) {
            Ok(made) => {
                work::tie_made(&self.qt_thread(), &self.shared(), &edit, &sioul_core::links::contract_uri(if id.is_empty() { &made } else { &id }));
                QString::default()
            }
            Err(e) => QString::from(&e),
        }
    }

    fn remove_contract(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::contracts::remove(&id.to_string()))
    }

    fn contract_letter(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::contracts::letter(&id.to_string()))
    }

    fn contract_from(&self, subject: &QString, from: &QString) -> QString {
        QString::from(&crate::contracts::from_card(&subject.to_string(), &from.to_string()))
    }

    fn routines(&self) -> QString {
        QString::from(&work::routines(&self.shared()))
    }

    fn share_status(&self, folder: &QString) -> QString {
        QString::from(&crate::share::status(&folder.to_string()))
    }

    fn start_sharing(self: Pin<&mut Self>, folder: &QString, passphrase: &QString, again: &QString) -> QString {
        let problem = crate::share::start(&folder.to_string(), &passphrase.to_string(), &again.to_string());
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn stop_sharing(self: Pin<&mut Self>) -> QString {
        let shared = self.shared();
        QString::from(&crate::share::stop(&shared.hours, &shared.issues))
    }

    fn share_candidates(&self) -> QString {
        QString::from(&json(&crate::share::candidates()))
    }

    fn set_share_projects(self: Pin<&mut Self>, on: bool) -> QString {
        let problem = crate::share::set_projects(&self.shared().hours, on);
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn set_share_never(self: Pin<&mut Self>, folders: &QString) -> QString {
        let problem = crate::share::set_never(&folders.to_string());
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn folders_in(&self, path: &QString) -> QString {
        QString::from(&crate::share::folders_in(&path.to_string()))
    }

    fn files_access(&self) -> bool {
        all_files_access()
    }

    fn ask_files_access(self: Pin<&mut Self>) {
        // SAFETY: android/main.cpp's, on Qt's thread.
        #[cfg(target_os = "android")]
        unsafe {
            sioul_android_ask_files_access()
        };
        let _ = self;
    }

    fn notes_documents(&self) -> QString {
        QString::from(&crate::storage::notes_documents(self.files_access()))
    }

    fn share_now(self: Pin<&mut Self>) {
        // Asked: the server looked at within the minute (the guide's "Exchange now"), a refused password once more.
        crate::share::asked_now(None);
        crate::share::exchange(&self.qt_thread(), &self.shared());
    }

    fn export_time_csv(mut self: Pin<&mut Self>, project: &QString, from: &QString, to: &QString, target: &QString) -> QString {
        match crate::projects::export_time_csv(&self.shared(), &project.to_string(), &from.to_string(), &to.to_string(), &target.to_string()) {
            Ok(path) => {
                self.as_mut().set_status(QString::from(&say("time-exported", &[("path", path)])));
                QString::default()
            }
            Err(e) => QString::from(&e),
        }
    }

    fn change_line(self: Pin<&mut Self>, uri: &QString, shown: &QString, label: &QString, amount: f64, date: &QString) -> QString {
        QString::from(&crate::projects::change_line(&self.qt_thread(), &self.shared(), &uri.to_string(), &shown.to_string(), &label.to_string(), amount, &date.to_string()))
    }

    fn remove_line(self: Pin<&mut Self>, uri: &QString, shown: &QString) -> QString {
        QString::from(&crate::projects::remove_line(&self.qt_thread(), &self.shared(), &uri.to_string(), &shown.to_string()))
    }

    fn noise_url(&self, kind: &QString) -> QString {
        match sioul_core::sounds::noise_file(&config::cache_dir().join("sounds"), &kind.to_string()) {
            Ok(path) => QString::from(&file_url(&path)),
            Err(_) => QString::default(),
        }
    }

    fn live_sound_start(&self, kind: &QString, volume: f64) -> bool {
        let started = crate::livesound::start(&kind.to_string(), volume);
        if started {
            // The files made where a sound could not be made as it plays: none is needed.
            sioul_core::sounds::clear_files(&config::cache_dir().join("sounds"));
        }
        started
    }

    fn live_sound_volume(&self, volume: f64) {
        crate::livesound::volume(volume);
    }

    fn live_sound_stop(&self) {
        crate::livesound::stop();
    }

    fn calm_sounds(&self) -> QString {
        QString::from(&work::calm_sounds(&self.shared()))
    }

    fn attach_to_event(self: Pin<&mut Self>, uid: &QString, key: &QString, rid: &QString) -> QString {
        QString::from(&crate::appointments::attach_to_event(&self.qt_thread(), &self.shared(), &uid.to_string(), &key.to_string(), &rid.to_string()))
    }

    fn detach_from_event(self: Pin<&mut Self>, uid: &QString) -> QString {
        QString::from(&crate::appointments::detach_from_event(&self.qt_thread(), &self.shared(), &uid.to_string()))
    }

    fn steps_for_event(self: Pin<&mut Self>, key: &QString, rid: &QString) -> QString {
        QString::from(&crate::appointments::steps_for_event(&self.qt_thread(), &self.shared(), &key.to_string(), &rid.to_string()))
    }

    fn event_pairing(&self, key: &QString) -> QString {
        QString::from(&crate::appointments::pairing(&self.shared(), &key.to_string()))
    }

    fn bring_back(self: Pin<&mut Self>, uid: &QString) -> QString {
        QString::from(&work::bring_back(&self.qt_thread(), &self.shared(), &uid.to_string()))
    }

    fn set_step_after(self: Pin<&mut Self>, uid: &QString, after: bool) -> QString {
        let (qt, shared, uid) = (self.qt_thread(), self.shared(), uid.to_string());
        // The step's file read and written on a thread of its own, never the window's (the owner's rule of
        // 15 December 2026): what it refuses is said on the status line; the card reads the step again
        // once it is written.
        crate::spawn_named("backend", move || {
            let answer: serde_json::Value = serde_json::from_str(&work::set_step_after(&qt, &shared, &uid, after)).unwrap_or_default();
            if let Some(error) = answer["error"].as_str().filter(|e| !e.is_empty()) {
                tell(&qt, &shared, error.to_string());
            }
        });
        QString::default()
    }

    fn save_journey(self: Pin<&mut Self>, key: &QString, journey: &QString) -> QString {
        QString::from(&pim::save_journey(&self.qt_thread(), &self.shared(), &key.to_string(), &journey.to_string()))
    }

    fn untie_leg(self: Pin<&mut Self>, key: &QString) -> QString {
        QString::from(&pim::untie_leg(&self.qt_thread(), &self.shared(), &key.to_string()))
    }

    fn journey_targets(&self, key: &QString) -> QString {
        QString::from(&pim::journey_targets(&self.shared(), &key.to_string()))
    }

    fn tie_journey(self: Pin<&mut Self>, key: &QString, target: &QString) {
        pim::tie_journey(&self.qt_thread(), &self.shared(), &key.to_string(), &target.to_string());
    }

    fn set_journey_way(self: Pin<&mut Self>, key: &QString, way: &QString) {
        pim::set_journey_way(&self.qt_thread(), &self.shared(), &key.to_string(), &way.to_string());
    }

    fn set_journey_driver(self: Pin<&mut Self>, key: &QString, name: &QString, address: &QString) {
        pim::set_journey_driver(&self.qt_thread(), &self.shared(), &key.to_string(), &name.to_string(), &address.to_string());
    }

    fn answer_drive(self: Pin<&mut Self>, key: &QString, yes: bool) {
        pim::answer_drive(&self.qt_thread(), &self.shared(), &key.to_string(), yes);
    }

    fn make_step_of(self: Pin<&mut Self>, uid: &QString, bigger: &QString, confirmed: bool) -> QString {
        QString::from(&work::make_step_of(&self.qt_thread(), &self.shared(), &uid.to_string(), &bigger.to_string(), confirmed))
    }

    fn fold_step(self: Pin<&mut Self>, uid: &QString, confirmed: bool) -> QString {
        QString::from(&work::fold_step(&self.qt_thread(), &self.shared(), &uid.to_string(), confirmed))
    }

    fn convert_item(self: Pin<&mut Self>, kind: &QString, key: &QString, line: i32, to: &QString) -> QString {
        let Ok(line) = usize::try_from(line) else { return QString::from(&tr().text("checklist-stale", None)) };
        QString::from(&work::convert_item(&self.qt_thread(), &self.shared(), &kind.to_string(), &key.to_string(), line, &to.to_string()))
    }

    fn move_step(self: Pin<&mut Self>, uid: &QString, before: &QString) -> QString {
        QString::from(&work::move_step(&self.qt_thread(), &self.shared(), &uid.to_string(), &before.to_string()))
    }

    fn move_task(self: Pin<&mut Self>, uid: &QString, list: &QString, confirmed: bool) -> QString {
        QString::from(&work::move_task(&self.qt_thread(), &self.shared(), &uid.to_string(), &list.to_string(), confirmed))
    }

    fn address_books(&self) -> QString {
        QString::from(&pim::books())
    }

    fn new_contact_book(&self) -> QString {
        QString::from(&pim::new_contact_book(&self.shared()))
    }

    fn find_places(self: Pin<&mut Self>, name: &QString) {
        let (qt, name) = (self.qt_thread(), name.to_string());
        let language = tr().text("qt-locale", None).chars().take(2).collect::<String>();
        crate::spawn_named("backend", move || {
            let found = sioul_sync::weather::places(&name, &language).map(|p| json(&p)).unwrap_or_else(|e| serde_json::json!({ "error": e.sentence(tr(), "Open-Meteo") }).to_string());
            let _ = qt.queue(move |mut sioul| sioul.as_mut().set_places_found(QString::from(&found)));
        });
    }

    fn set_weather_place(mut self: Pin<&mut Self>, name: &QString, latitude: f64, longitude: f64) {
        let name = name.to_string();
        let path = config_path();
        let written = if name.trim().is_empty() {
            ["weather.place", "weather.latitude", "weather.longitude"].iter().try_for_each(|k| config::set_value(&path, k, &config::SettingValue::Text(String::new())))
        } else {
            config::set_value(&path, "weather.place", &config::SettingValue::Text(name))
                .and_then(|()| config::set_value(&path, "weather.latitude", &config::SettingValue::Float(latitude)))
                .and_then(|()| config::set_value(&path, "weather.longitude", &config::SettingValue::Float(longitude)))
        };
        if let Err(e) = written {
            self.as_mut().set_status(QString::from(&e));
        }
        let _ = crate::files::remove_file(weather_cache());
        let _ = crate::files::remove_file(air_cache());
        self.as_mut().set_forecast(QString::default());
        update_weather(&self.qt_thread(), &self.shared());
        // The phone's card: no place, where to choose one; a new place, its forecast once fetched.
        crate::homecard::weather_seen(&self.shared().hours);
    }

    fn health_page(&self) -> QString {
        QString::from(&crate::health::page(&crate::mail::hidden_pim(&self.shared())))
    }

    fn save_medicine(self: Pin<&mut Self>, id: &QString, edit: &QString) -> QString {
        QString::from(&crate::health::save_medicine(&self.shared().hours, &id.to_string(), &edit.to_string()))
    }

    fn save_prescription(self: Pin<&mut Self>, id: &QString, edit: &QString) -> QString {
        QString::from(&crate::health::save_prescription(&self.shared().hours, &id.to_string(), &edit.to_string()))
    }

    fn health_for_professional(&self, prescription: &QString) -> QString {
        QString::from(&crate::health::for_professional(&prescription.to_string()))
    }

    fn remove_health(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::health::remove(&self.shared().hours, &id.to_string()))
    }

    fn set_dose_taken(self: Pin<&mut Self>, key: &QString, taken: bool) -> QString {
        // The window's Taken: a dose of a day to come refused first; the alarms answer through `set_taken` alone.
        let problem = crate::health::window_taken(&self.shared().hours, &key.to_string(), taken, &sioul_core::zone::now());
        // Said in the status line and kept there a while (`tell`), routine news after it waiting (review of 36002ea, low 20);
        // a mark written, what to know besides (nothing read here to move its next doses), said the same way.
        let said = if problem.is_empty() && taken { crate::health::unmoved_note().unwrap_or_default() } else { problem.clone() };
        if !said.is_empty() {
            tell(&self.qt_thread(), &self.shared(), said);
        }
        // Your other computers know at once.
        crate::share::exchange(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn dose_not_taken(self: Pin<&mut Self>, key: &QString) {
        let problem = crate::health::not_taken(&self.shared().hours, &key.to_string());
        if !problem.is_empty() {
            tell(&self.qt_thread(), &self.shared(), problem);
        }
        crate::share::exchange(&self.qt_thread(), &self.shared());
    }

    fn dose_taken_at(self: Pin<&mut Self>, key: &QString, time: &QString) -> QString {
        let problem = crate::health::taken_late(&self.shared().hours, &key.to_string(), &time.to_string());
        // Written: what to know besides said in the status line, and the question
        // closes (review of 36002ea's check, low 16); a problem stays in it.
        if problem.is_empty()
            && let Some(note) = crate::health::unmoved_note()
        {
            tell(&self.qt_thread(), &self.shared(), note);
        }
        crate::share::exchange(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn dose_info(&self, key: &QString) -> QString {
        QString::from(&crate::health::dose_info(&key.to_string()))
    }

    fn dose_choose(self: Pin<&mut Self>, key: &QString, taken: bool) -> QString {
        let problem = crate::health::choose(&self.shared().hours, &key.to_string(), taken);
        // Your other devices know at once; the pages say it.
        crate::share::exchange(&self.qt_thread(), &self.shared());
        crate::health::show_health(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn device_off(self: Pin<&mut Self>, id: &QString, off: bool) -> QString {
        let problem = crate::health::device_off(&id.to_string(), off);
        crate::health::show_health(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn device_forget(self: Pin<&mut Self>, id: &QString) -> QString {
        // A phone forgotten: its word on where each person is starred taken out of the list (review of `phones`, L8).
        if let Err(e) = sioul_core::stars::forget_place(&sioul_core::everywhere::People::default_path(), &id.to_string()) {
            eprintln!("sioul: stars: {e}");
        }
        QString::from(&crate::health::device_forget(&id.to_string()))
    }

    fn devices(&self) -> QString {
        QString::from(&crate::share::devices(&self.shared().hours))
    }

    fn phone_card(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::phonecard::view())
    }

    fn phone_card_back(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::phonecard::back())
    }

    fn phone_allow(self: Pin<&mut Self>, what: &QString) -> QString {
        QString::from(&crate::phonecard::ask(&what.to_string()))
    }

    fn restricted_step(self: Pin<&mut Self>, step: &QString) -> QString {
        crate::access::restricted_step(&step.to_string());
        QString::from(&crate::phonecard::view())
    }

    fn device_say(self: Pin<&mut Self>, id: &QString, field: &QString, value: &QString) -> QString {
        let (id, field) = (id.to_string(), field.to_string());
        // A phone's calls: their value before, for Undo.
        let before = field.starts_with("calls.").then(|| sioul_core::calls_line::raw(&config_path(), &id)).flatten();
        let (problem, undo) = crate::share::say_of_device_said(&self.shared().hours, &id, &field, &value.to_string());
        // A change that did more than the cell pressed, or replaced a table of your own: said with Undo, which
        // puts the phone's value back as it was (`calls_line::put_raw`) and its table again.
        if let Some(line) = undo {
            let (qt, shared) = (self.qt_thread(), self.shared());
            crate::mail::offer_back(&qt, &shared, line, move |_, shared| {
                let problem = sioul_core::calls_line::put_raw(&config_path(), &id, before.as_deref()).err().unwrap_or_default();
                let hours_kept = shared.hours.clone();
                crate::spawn_named("backend", move || crate::calls::refresh(&hours_kept, true));
                problem
            });
        }
        // What a device is for, or a cell of its line: what now brings on this device is said and
        // shown again at once, as when the hours change (docs/areas.md, "What each device is for").
        // What a phone lets ring changes nothing shown: its calls' table is made again (`share::say_of_device_said`).
        if problem.is_empty() && field != "name" && !field.starts_with("calls.") {
            let (qt, shared) = (self.qt_thread(), self.shared());
            crate::nowkept::ask(&qt, &shared);
            show(&qt, &shared);
            work::show_work(&qt, &shared);
            mail::show_mail(&qt, &shared);
        }
        QString::from(&problem)
    }

    fn needs(&self) -> QString {
        QString::from(&crate::health::needs_page())
    }

    fn save_needs(self: Pin<&mut Self>, edit: &QString, shown: &QString) -> QString {
        let (edit, shown) = (edit.to_string(), shown.to_string());
        // The plan goes around them after; the Health page reads its days again
        // (they are set in Settings ▸ Hours, away from it).
        days_job(self.qt_thread(), self.shared(), move |_, shared| crate::health::save_needs(&shared.hours, &edit, &shown));
        QString::default()
    }

    fn save_gesture(self: Pin<&mut Self>, asked: &QString) {
        let (qt, shared, asked) = (self.qt_thread(), self.shared(), asked.to_string());
        crate::spawn_named("backend", move || crate::health::save_gesture(&qt, &shared, &asked));
    }

    fn skip_need(self: Pin<&mut Self>, key: &QString, skip: bool) -> QString {
        let key = key.to_string();
        days_job(self.qt_thread(), self.shared(), move |_, shared| crate::health::skip_today(&shared.hours, &key, skip));
        QString::default()
    }

    fn needs_today(&self) -> QString {
        QString::from(&crate::health::needs_today())
    }

    fn refresh_health(self: Pin<&mut Self>) {
        crate::health::show_health(&self.qt_thread(), &self.shared());
    }

    fn show_health_week(self: Pin<&mut Self>, day: &QString) {
        crate::health::show_week(&day.to_string());
        crate::health::show_health(&self.qt_thread(), &self.shared());
    }

    fn drag_need(self: Pin<&mut Self>, edit: &QString) -> QString {
        let edit = edit.to_string();
        // The plan goes around it as that day has it now; the page shows it.
        days_job(self.qt_thread(), self.shared(), move |qt, shared| crate::health::drag_need(qt, shared, &edit));
        QString::default()
    }

    fn had_need(self: Pin<&mut Self>, edit: &QString) -> QString {
        let edit = edit.to_string();
        days_job(self.qt_thread(), self.shared(), move |qt, shared| crate::health::had_need(qt, shared, &edit));
        QString::default()
    }

    fn need_every_day(self: Pin<&mut Self>, edit: &QString) -> QString {
        let edit = edit.to_string();
        days_job(self.qt_thread(), self.shared(), move |qt, shared| crate::health::every_day(qt, shared, &edit));
        QString::default()
    }

    fn new_event_minutes(&self) -> i32 {
        i32::try_from(load_config().agenda.new_event_minutes()).unwrap_or(30)
    }

    fn set_event_status(self: Pin<&mut Self>, key: &QString, status: &QString) -> QString {
        QString::from(&pim::set_event_status(&self.qt_thread(), &self.shared(), &key.to_string(), &status.to_string()))
    }

    fn event_point(&self, geo: &QString, location: &QString) -> QString {
        QString::from(&crate::eventplace::point(&geo.to_string(), &location.to_string()))
    }

    fn locate_place(self: Pin<&mut Self>, location: &QString) -> QString {
        QString::from(&crate::eventplace::locate(&self.qt_thread(), &location.to_string()))
    }

    fn suggest_addresses(self: Pin<&mut Self>, typed: &QString, agenda: &QString) {
        let loaded = crate::work::loaded(&self.shared());
        crate::eventplace::suggest(&self.qt_thread(), &loaded, &typed.to_string(), &agenda.to_string());
    }

    fn keep_point(&self, label: &QString, lat: f64, lon: f64) {
        crate::eventplace::keep_point(&self.qt_thread(), &label.to_string(), lat, lon);
    }

    fn first_time(&self, which: &QString) -> bool {
        crate::eventplace::first_time(&which.to_string())
    }

    fn address_service(&self) -> QString {
        QString::from(&crate::eventplace::service_name())
    }

    fn suggests_addresses(&self) -> bool {
        // A demo profile asks no service: nothing to say of one.
        load_config().agenda.suggests_addresses() && !offline()
    }

    fn map_tiles(&self) -> QString {
        QString::from(&crate::map::tiles(&self.shared()))
    }

    fn for_you_day(self: Pin<&mut Self>, edit: &QString) -> QString {
        QString::from(&crate::foryou::change_day(&self.qt_thread(), &self.shared(), &edit.to_string()))
    }

    fn way_known(&self, asked: &QString) -> QString {
        QString::from(&crate::ways::known(&asked.to_string()))
    }

    fn say_way_time(self: Pin<&mut Self>, asked: &QString) -> QString {
        QString::from(&crate::ways::say_time(&self.qt_thread(), &self.shared(), &asked.to_string()))
    }

    fn change_need(self: Pin<&mut Self>, edit: &QString) -> QString {
        let edit = edit.to_string();
        // The plan goes around it as that day has it now; the page shows it.
        days_job(self.qt_thread(), self.shared(), move |_, shared| crate::health::change_need(&shared.hours, &edit));
        QString::default()
    }

    fn health_settings(&self) -> QString {
        QString::from(&crate::health::settings_view())
    }

    fn wake_settings(&self, which: &QString) {
        crate::wake::open_settings(&which.to_string());
    }

    fn try_wake(&self) -> QString {
        QString::from(&crate::wake::try_now())
    }

    fn set_overlap_aside(self: Pin<&mut Self>, key: &QString) -> QString {
        let problem = crate::pim::set_overlap_aside(&key.to_string());
        pim::show_pim(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn move_need(self: Pin<&mut Self>, key: &QString, minutes: i32, time: &QString) -> QString {
        let (key, time) = (key.to_string(), time.to_string());
        // The plan goes around it where it is now.
        days_job(self.qt_thread(), self.shared(), move |_, shared| crate::health::move_today(&shared.hours, &key, i64::from(minutes), &time));
        QString::default()
    }

    fn needs_later(&self) -> i32 {
        i32::try_from(crate::health::later_minutes()).unwrap_or(15)
    }

    fn missed_doses(&self) -> QString {
        QString::from(&crate::health::missed(&self.shared().hours))
    }

    // Both off the window's thread: Android waits for the window to answer
    // when it puts Sioul away, and an exchange can take seconds.
    fn going_away(mut self: Pin<&mut Self>) {
        self.as_mut().set_away(true);
        AWAY.store(true, Ordering::SeqCst);
        // A « Sync now » pressed before: its answers end here (review 49, R49-1).
        if let Ok(mut asked) = self.shared().sync_asked.lock() {
            asked.forget();
        }
        // How the pages were left, written at once by its own thread, and each change until
        // Sioul is back (the page shown, a scroll, kept as it leaves): Android may end it now.
        self.shared().view_writer.flush();
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || crate::alarms::schedule(&hours_kept));
        // The views as Sioul leaves them, and the Porch's triages, kept now for the next start:
        // Android may end Sioul put away (lastview.rs, porchcopy.rs).
        {
            let shared = self.shared();
            crate::spawn_named("lastview", move || {
                crate::lastview::write_now(&shared);
                crate::porchcopy::write_now(&shared);
            });
        }
        // The kept reading's copy for the next start, at once when anything was read since the
        // last one (else at most every ten minutes): Android may end Sioul put away.
        let _ = crate::work::keep_copy_now(&self.shared());
        // The events' reminders as they are, for Android's alarm clock (`eventalarms`).
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || crate::eventalarms::schedule(&hours_kept));
        // The home screen's card as Sioul leaves it, drawn at once (homecard.rs).
        crate::homecard::now(&self.shared().hours);
        crate::share::set_shown(false);
        let (qt, shared) = (self.qt_thread(), self.shared());
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            // The settings changed just before: written first, half a second at most, before the
            // sharing may take the configuration's lock; what is left kept for the next start,
            // since Android may end Sioul now (review 10 R10-5).
            settle_settings(&shared, std::time::Duration::from_millis(500));
            // A draft's last words, saved by its window as Sioul went away: written, half a second
            // at most; what still waits kept for the next start (review 11 R11-3).
            settle_drafts(&shared, std::time::Duration::from_millis(500));
            crate::mail::quiet_watchers(&shared);
            crate::mail::finish_all(&qt, &shared);
            crate::share::closing(&hours_kept);
            // The closed claims go up at once.
            crate::share::nudge(&qt, &shared, 0, false);
        });
    }

    fn set_hidden(self: Pin<&mut Self>, hidden: bool) {
        if cfg!(target_os = "android") {
            return;
        }
        HIDDEN.store(hidden, Ordering::SeqCst);
        // Hidden in the tray: how the pages were left, written at once (`viewstate`); shown, the usual second again.
        if hidden {
            self.shared().view_writer.flush();
        } else {
            self.shared().view_writer.back();
        }
        // Shown again: the others' news each minute again, then slower (`remote::CALM`).
        if !hidden {
            crate::share::stir();
        }
        let shared = self.shared();
        // Shown again: the kept reading's next update looks at every file by its stamp.
        if !hidden {
            crate::work::look_at_everything(&shared);
        }
        if !hidden && shared.views_job.deferred.swap(false, Ordering::SeqCst) {
            show(&self.qt_thread(), &shared);
        }
    }

    fn back_here(mut self: Pin<&mut Self>) {
        self.as_mut().set_away(false);
        AWAY.store(false, Ordering::SeqCst);
        // The phone may have landed elsewhere meanwhile: the zone looked at again, off this thread.
        if let Some(zone) = sioul_core::zone::here() {
            zone.look();
        }
        self.shared().view_writer.back();
        self.as_mut().take_taps();
        // On the screen: the notices to know posted while the phone was not in use start their minutes now.
        crate::spawn_named("backend", crate::eventalarms::seen);
        // What was asked while away, computed once now.
        let (qt, shared) = (self.qt_thread(), self.shared());
        // What another program or a sync app wrote meanwhile: found by the stamps at the next update.
        crate::work::look_at_everything(&shared);
        if shared.views_job.deferred.swap(false, Ordering::SeqCst) | shared.mail_job.deferred.swap(false, Ordering::SeqCst) {
            show(&qt, &shared);
        }
        if shared.agenda_job.deferred.swap(false, Ordering::SeqCst) {
            crate::agenda::show_agenda(&qt, &shared);
        }
        // Where the phone is now, before the next minute.
        crate::here::follow(&qt, &shared);
        // What now is for, asked while away (a change of the hours heard meanwhile).
        if shared.now_job.deferred.swap(false, Ordering::SeqCst) {
            crate::nowkept::ask(&qt, &shared);
        }
        if shared.pim_job.deferred.swap(false, Ordering::SeqCst) {
            pim::show_pim(&qt, &shared);
        }
        if shared.work_job.deferred.swap(false, Ordering::SeqCst) {
            work::show_work(&qt, &shared);
        }
        if shared.health_job.deferred.swap(false, Ordering::SeqCst) {
            crate::health::show_health(&qt, &shared);
        }
        if shared.time_job.deferred.swap(false, Ordering::SeqCst) {
            crate::projects::show_time(&qt, &shared);
        }
        if shared.projects_job.deferred.swap(false, Ordering::SeqCst) {
            crate::projects::show_page(&qt, &shared);
        }
        if shared.ties_job.deferred.swap(false, Ordering::SeqCst) {
            crate::work::make_ties(&shared);
        }
        crate::share::set_shown(true);
        // Something shared to Sioul, a mailto: link opened with it: its draft (docs/android.md, "Sharing").
        crate::outside::take(self.as_mut());
        crate::spawn_named("backend", || crate::outside::publish(true));
        // A "Pause" pressed on the quick-settings tile or the home screen's shortcut (docs/pauses.md).
        crate::pauses::tick(&self.qt_thread(), &self.shared());
        let now = jiff::Timestamp::now().as_second();
        self.shared().active.store(now, std::sync::atomic::Ordering::Relaxed);
        let (qt, shared) = (self.qt_thread(), self.shared());
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            // A session begins again: up, said to your other devices (docs/database.md, "Devices").
            crate::devices::window_opened(&hours_kept);
            let _ = crate::share::keeper("health", sioul_sync::lease::Rule::FollowsYou, now, false);
            // What the other devices marked meanwhile comes down, and is read;
            // mail and calendars fetched now, not when their pauses end.
            crate::share::nudge(&qt, &shared, 0, true);
            crate::mail::wake_watchers(&shared);
        });
    }

    /// What was tapped while Sioul was away or before it started, each
    /// opened once, in the order it was tapped (docs/android.md, "What a
    /// tap opens"): a dose's reminder (its question), Sioul's notices (their
    /// things by their addresses; an older notice's as it said), the home
    /// screen's card (the Porch or a message on it, Now on its step, the
    /// Agenda or an event in it: homecard.rs). Taken as the window comes
    /// back (`back_here`) and as it starts (`start`): the same tap is never
    /// taken twice, and a notice's older than five minutes opens nothing.
    /// Nothing off Android. The notices' and the card's are taken by their
    /// own thread (`Shared::taps`, one taking after the other: Java's
    /// preferences, Kept with the KeyStore, an event's file found among the
    /// calendars), each said back to the window in the order tapped (I/O
    /// audit #11); a dose's, here as before (the doses' code waits for their
    /// redesign), so it still comes first.
    fn take_taps(mut self: Pin<&mut Self>) {
        if !cfg!(target_os = "android") {
            return;
        }
        if let Some(key) = crate::alarms::opened() {
            self.as_mut().reminder_opened(QString::from("dose"), QString::default(), QString::from(&key));
        }
        let qt = self.qt_thread();
        let queue = self.shared().taps.clone();
        queue.put(
            "taps",
            Box::new(move || {
                let mut taps = crate::eventalarms::opened();
                taps.extend(crate::homecard::opened().map(|(kind, uri, key)| (kind.to_string(), uri, key)));
                if taps.is_empty() {
                    return;
                }
                let _ = qt.queue(move |mut sioul| {
                    for (kind, uri, key) in taps {
                        sioul.as_mut().reminder_opened(QString::from(&kind), QString::from(&uri), QString::from(&key));
                    }
                });
            }),
        );
    }

    fn touch(self: Pin<&mut Self>) {
        self.shared().active.store(jiff::Timestamp::now().as_second(), std::sync::atomic::Ordering::Relaxed);
    }

    fn set_health(self: Pin<&mut Self>, key: &QString, value: &QString) -> QString {
        QString::from(&crate::health::set_setting(&self.shared().hours, &key.to_string(), &value.to_string()))
    }

    fn movement_minutes(&self) -> i32 {
        crate::health::movement_minutes()
    }

    fn chat_minute(self: Pin<&mut Self>) -> bool {
        crate::health::chat_minute(&self.shared().hours)
    }

    fn chats_covered(&self) -> bool {
        crate::health::chats_covered()
    }

    fn memo_url(&self) -> QString {
        QString::from(&work::memo_url())
    }

    fn memo_recorded(self: Pin<&mut Self>, url: &QString) -> QString {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let url = work::memo_settled(&url.to_string());
        work::show_work(&qt, &shared);
        QString::from(&work::note_path_of(&url))
    }

    fn set_notes_view(self: Pin<&mut Self>, show: &QString, kind: &QString) {
        crate::notesview::set_view(&self.qt_thread(), &self.shared(), &show.to_string(), &kind.to_string());
    }

    fn view_flag(&self, name: &QString) -> bool {
        work::view_flag(&self.shared(), &name.to_string())
    }

    fn set_view_flag(self: Pin<&mut Self>, name: &QString, value: bool) {
        work::set_view_flag(&self.shared(), &name.to_string(), value);
    }

    fn view_number(&self, name: &QString) -> f64 {
        work::view_number(&self.shared(), &name.to_string())
    }

    fn set_view_number(self: Pin<&mut Self>, name: &QString, value: f64) {
        work::set_view_number(&self.shared(), &name.to_string(), value);
    }

    fn view_text(&self, name: &QString) -> QString {
        QString::from(&work::view_text(&self.shared(), &name.to_string()))
    }

    fn set_view_text(self: Pin<&mut Self>, name: &QString, value: &QString) {
        work::set_view_text(&self.shared(), &name.to_string(), &value.to_string());
    }

    fn view_display(&self, view: &QString) -> QString {
        QString::from(&crate::viewdisplays::shown(&self.shared(), &view.to_string()))
    }

    fn set_view_display(self: Pin<&mut Self>, view: &QString, display: &QString) {
        crate::viewdisplays::keep(&self.qt_thread(), &self.shared(), &view.to_string(), &display.to_string());
    }

    fn reload_view_displays(self: Pin<&mut Self>) {
        crate::viewdisplays::reload(&self.qt_thread(), &self.shared());
    }

    fn site_list(&self) -> QString {
        QString::from(&crate::sites::list(&self.shared().hours))
    }

    fn site_notified(self: Pin<&mut Self>, id: &QString, key: &QString, title: &QString, text: &QString) -> bool {
        crate::sites::notified(&self.qt_thread(), &self.shared(), &id.to_string(), &key.to_string(), &title.to_string(), &text.to_string())
    }

    fn site_notice_closed(&self, id: &QString, key: &QString) {
        crate::sites::withdrawn(&id.to_string(), &key.to_string());
    }

    fn site_seen(self: Pin<&mut Self>, id: &QString) {
        crate::sites::seen(&self.qt_thread(), &id.to_string());
    }

    fn site_notices(&self) -> QString {
        QString::from(&crate::sites::waiting(&self.shared().hours))
    }

    fn site_for_sender(&self, sender: &QString) -> QString {
        QString::from(&crate::sites::announced_by(&sender.to_string()))
    }

    fn set_site(mut self: Pin<&mut Self>, id: &QString, field: &QString, value: &QString) -> QString {
        let (field, value) = (field.to_string(), value.to_string());
        let setting = match field.as_str() {
            "realtime" | "muted" | "background" | "microphone" | "camera" | "screen" | "clipboard" | "discard" => config::SettingValue::Bool(value == "true"),
            "site" | "area" | "name" => config::SettingValue::Text(value.trim().to_string()),
            // Your categories, as a JSON list of words.
            "categories" => config::SettingValue::Texts(serde_json::from_str::<Vec<String>>(&value).unwrap_or_default().into_iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect()),
            // Only an encrypted address: a site's sign-in never travels in clear.
            "url" if value.trim().starts_with("https://") => config::SettingValue::Text(value.trim().to_string()),
            "url" => return QString::from(&tr().text("site-https-only", None)),
            _ => return QString::default(),
        };
        let result = config::set_value(&config_path(), &format!("site.{}.{field}", id), &setting);
        self.as_mut().sites_changed();
        QString::from(&result.err().unwrap_or_default())
    }

    fn site_presets(&self, country: &QString, region: &QString) -> QString {
        QString::from(&crate::sites::presets(&country.to_string(), &region.to_string()))
    }

    fn add_site(mut self: Pin<&mut Self>, edit: &QString) -> QString {
        let edit = edit.to_string();
        let answer = crate::sites::add(&edit);
        work::tie_made(&self.qt_thread(), &self.shared(), &edit, &made_id(&answer).map(|id| sioul_core::links::site_uri(&id)).unwrap_or_default());
        self.as_mut().sites_changed();
        QString::from(&answer)
    }

    fn site_presets_tree(&self) -> QString {
        QString::from(&crate::sites::presets_tree())
    }

    fn add_sites(mut self: Pin<&mut Self>, rows: &QString) -> QString {
        let answer = crate::sites::add_many(&rows.to_string());
        self.as_mut().sites_changed();
        QString::from(&answer)
    }

    fn move_site(mut self: Pin<&mut Self>, id: &QString, delta: i32) -> QString {
        let said = crate::sites::move_site(&id.to_string(), i64::from(delta));
        self.as_mut().sites_changed();
        QString::from(&said)
    }

    fn remove_site(&self, token: &QString, id: &QString) {
        crate::sites::remove_off(&self.qt_thread(), &self.shared(), token.to_string(), id.to_string());
    }

    fn site_open(&self, id: &QString, look: &QString) -> QString {
        QString::from(&crate::siteview::open(&id.to_string(), &look.to_string()))
    }

    fn site_check(&self, id: &QString) {
        crate::sites::check_off(&self.qt_thread(), id.to_string());
    }

    fn sites_outside(&self, engine: &QString) {
        crate::sites::outside_off(&self.qt_thread(), engine.to_string());
    }

    fn set_site_outside(&self, id: &QString, engine: &QString) {
        crate::sites::set_outside_off(&self.qt_thread(), id.to_string(), engine.to_string());
    }

    fn app_password_for(&self, host: &QString) -> QString {
        let words = sioul_sync::AppPasswords::only_at(host.to_string().trim().trim_end_matches('.')).and_then(sioul_sync::AppPasswords::words);
        QString::from(&match words {
            Some((guide, field, url)) => serde_json::json!({ "guide": tr().text(guide, None), "field": tr().text(field, None), "url": url }).to_string(),
            None => "{}".to_string(),
        })
    }

    fn google_built_in(&self) -> bool {
        sioul_sync::google::built_in().is_some()
    }

    fn call_devices(&self) -> QString {
        QString::from(&serde_json::to_string(&load_config().calls).unwrap_or_default())
    }

    fn calls_script(&self) -> QString {
        QString::from(include_str!("calls.js"))
    }

    fn set_call_device(mut self: Pin<&mut Self>, which: &QString, name: &QString) -> QString {
        let which = which.to_string();
        if !matches!(which.as_str(), "camera" | "microphone" | "speaker") {
            return QString::default();
        }
        let name = name.to_string().trim().to_string();
        let result = config::set_value(&config_path(), &format!("calls.{which}"), &config::SettingValue::Text(name));
        self.as_mut().sites_changed();
        QString::from(&result.err().unwrap_or_default())
    }

    fn bitwarden_state(&self) -> QString {
        QString::from(&crate::sites::bitwarden_state(&self.shared()))
    }

    fn bitwarden_unlock(self: Pin<&mut Self>, password: &QString, provider: i32, code: &QString) -> i32 {
        let (shared, password, code) = (self.shared(), password.to_string(), code.to_string());
        crate::sites::bitwarden_later(&self.qt_thread(), move || crate::sites::bitwarden_unlock(&shared, &password, provider, &code))
    }

    fn bitwarden_lock(mut self: Pin<&mut Self>) {
        crate::sites::bitwarden_lock(&self.shared());
        self.as_mut().bitwarden_locked();
    }

    fn bitwarden_send_code(self: Pin<&mut Self>, password: &QString) -> i32 {
        let password = password.to_string();
        crate::sites::bitwarden_later(&self.qt_thread(), move || crate::sites::bitwarden_send_code(&password))
    }

    fn bitwarden_passkey_begin(self: Pin<&mut Self>) -> i32 {
        crate::sites::bitwarden_later(&self.qt_thread(), crate::sites::bitwarden_passkey_begin)
    }

    fn bitwarden_passkey(self: Pin<&mut Self>, answer: &QString) -> i32 {
        let (shared, answer) = (self.shared(), answer.to_string());
        crate::sites::bitwarden_later(&self.qt_thread(), move || crate::sites::bitwarden_passkey(&shared, &answer))
    }

    fn bitwarden_search(self: Pin<&mut Self>, url: &QString, site: &QString, user: &QString) -> QString {
        QString::from(&crate::sites::bitwarden_search(&self.qt_thread(), &self.shared(), &url.to_string(), &site.to_string(), &user.to_string()))
    }

    fn bitwarden_site(&self, url: &QString) -> QString {
        QString::from(&crate::sites::bitwarden_site(&self.shared(), &url.to_string()))
    }

    fn bitwarden_login(&self, url: &QString, id: &QString) -> QString {
        QString::from(&crate::sites::bitwarden_login(&self.shared(), &url.to_string(), &id.to_string()))
    }

    fn bitwarden_fill(&self, url: &QString, id: &QString) -> QString {
        // The page's address with its host in ASCII, as the page's own origin says it: QML
        // hands it as Qt shows it, a name in other alphabets in its own letters.
        let encoded = String::from_utf8_lossy(cxx_qt_lib::QUrl::from(url).to_encoded().as_slice()).into_owned();
        QString::from(&crate::sites::bitwarden_fill(&self.shared(), &url.to_string(), &encoded, &id.to_string()))
    }

    fn site_fill_waiting(&self) -> QString {
        QString::from(&crate::sitefill::waiting())
    }

    fn site_fill_chosen(&self, serial: i32, id: &QString) {
        crate::sitefill::chosen(serial, &id.to_string());
    }

    fn site_fill_cancelled(&self, serial: i32) {
        crate::sitefill::cancelled(serial);
    }

    fn map_view(&self) -> QString {
        QString::from(&crate::map::view(&self.shared()))
    }

    fn locate_addresses(mut self: Pin<&mut Self>, allow: bool) {
        if allow && !load_config().map.geocode {
            if let Err(e) = config::set_value(&config_path(), "map.geocode", &config::SettingValue::Bool(true)) {
                self.as_mut().set_status(QString::from(&e));
                return;
            }
        }
        crate::map::locate(&self.qt_thread(), &self.shared());
    }

    fn refresh_mode(mut self: Pin<&mut Self>) {
        // The notes folder read again: a drive plugged in or taken out is seen within a minute.
        notes_folder_now(&self.qt_thread(), &self.shared());
        // Where Sioul's lists are, and whether every device knows the new places yet.
        storage_move_now(&self.shared().hours, &self.qt_thread());
        // Doses to remind, errands to make: off the window's thread.
        let (qt, shared_tick) = (self.qt_thread(), self.shared());
        crate::spawn_named("health-tick", move || crate::health::tick(&qt, &shared_tick));
        // The time running, in the focus window and its notification: what changed
        // elsewhere (another device, the command line), or while a phone had Sioul put away.
        let (qt_time, shared_time) = (self.qt_thread(), self.shared());
        crate::spawn_named("time-note", move || crate::work::focus_said(&qt_time, &shared_time));
        // The spam filter trains again by itself, plugged in and idle, on the computer that made its table.
        let qt_spam = self.qt_thread();
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("spam-by-itself", move || crate::spam::by_itself(&hours_kept, qt_spam));
        // The pauses: free time ended by itself, the do-not-disturb as the pauses are (docs/pauses.md).
        crate::pauses::tick(&self.qt_thread(), &self.shared());
        // The Bitwarden vault locked once unused as long as you chose, away or not
        // (Accounts, the password manager's card); what holds something of it lets it go.
        let lock_after = load_config().bitwarden.lock_after.unwrap_or(0);
        if crate::sites::bitwarden_lock_if_idle(&self.shared(), lock_after, jiff::Timestamp::now().as_second()) {
            let words = tr().text("bitwarden-locked", None);
            self.as_mut().set_status(QString::from(&words));
            self.as_mut().bitwarden_locked();
        }
        // Put away on a phone: the reminders only, and an exchange every five
        // minutes; the rest waits until it is back (Android stops an app that
        // works in the background, and nobody looks at its pages then). Until
        // 10 November 2026 the topics' jobs below ran before this, put away
        // too: day one's walk over every message kept here, and the judging
        // of two thousand messages a minute once a table arrived (the
        // background step judges five hundred at each of its own). With the
        // Porch's making, a second or more each time on a phone, they could
        // keep the window's process above a core in the back, where Android
        // stops an app that does so.
        // What reads what Sioul keeps at the minute, off the window's thread
        // (docs/store.md, "Threads"), one minute's after the other: the
        // extensions' state, the sharing's memory and its lanes.
        static MINUTE: Mutex<()> = Mutex::new(());
        let away = *self.as_ref().away();
        let (qt_minute, shared_minute) = (self.qt_thread(), self.shared());
        crate::spawn_named("minute", move || {
            let Some(_busy) = one_at_a_time(&MINUTE) else { return };
            if away {
                if sioul_core::zone::now().minute() % 5 == 0 {
                    crate::share::exchange_tick(&qt_minute, &shared_minute);
                }
                // Notes, papers and letters as plain files on your server, every five minutes (`plainsync`).
                crate::plainsync::tick(&qt_minute, &shared_minute, true);
                return;
            }
            // The extensions enabled here: refreshed at start and every three hours, their list read once a day (docs/extensions.md).
            crate::extensions::tick(&qt_minute);
            // What changed here goes to your other computers, theirs comes in
            // (left out when a save's exchange just did it: `share::exchange_tick`).
            crate::share::exchange_tick(&qt_minute, &shared_minute);
            crate::share::nudge_tick(&qt_minute, &shared_minute);
            // Notes, papers and letters as plain files on your server, every two minutes (`plainsync`).
            crate::plainsync::tick(&qt_minute, &shared_minute, false);
        });
        if away {
            return;
        }
        // Your rules about tasks and events: what they show now, acted on once (docs/rules.md).
        crate::arrivals::items_tick(&self.qt_thread(), &self.shared());
        // A rule's notice held by What reaches you, told at its first moment allowed.
        crate::arrivals::told_tick(&self.qt_thread(), &self.shared());
        // Mail's topic presets start once, when the mail kept here is enough to judge (docs/topics.md).
        crate::topics::day_one_by_itself(&self.qt_thread(), &self.shared());
        // The mail kept here judged by the topics' table, a table that arrived the rest at the next looks.
        crate::topics::judge_by_itself(&self.qt_thread(), &self.shared());
        // The home screen's card: written again when its first frame ended, or five minutes went by.
        crate::homecard::tick(&self.shared().hours);
        // The time zone shown changed (Settings, or the system's own while
        // running: a phone landing elsewhere): every time is said again.
        if sioul_core::zone::turned() {
            let (qt, shared) = (self.qt_thread(), self.shared());
            show(&qt, &shared);
            pim::show_pim(&qt, &shared);
            work::show_work(&qt, &shared);
            crate::homecard::now(&self.shared().hours);
        }
        // Something handed by another application while the window stayed shown (split screen).
        crate::outside::take(self.as_mut());
        // The plan, made again on the clock.
        let now = sioul_core::zone::now();
        let (stamp, day) = (now.timestamp().as_second(), i64::from(now.date().year()) * 1000 + i64::from(now.date().day_of_year()));
        let shared = self.shared();
        // A one-time code on the Porch past its time: the Porch made again now.
        let until = CODES_UNTIL.load(Ordering::Relaxed);
        if until > 0 && stamp >= until && CODES_UNTIL.compare_exchange(until, 0, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
            show(&self.qt_thread(), &shared);
        }
        let last = shared.planned_at.load(Ordering::Relaxed);
        if last == 0 {
            shared.planned_at.store(stamp, Ordering::Relaxed);
            shared.planned_day.store(day, Ordering::Relaxed);
        } else if stamp - last >= REPLAN_EVERY || shared.planned_day.load(Ordering::Relaxed) != day {
            // A new day: the agenda and today's overlaps follow it too, and the
            // Porch's words of days (no mail report makes it again by itself).
            if shared.planned_day.load(Ordering::Relaxed) != day {
                pim::show_pim(&self.qt_thread(), &shared);
                show(&self.qt_thread(), &shared);
            }
            shared.planned_at.store(stamp, Ordering::Relaxed);
            shared.planned_day.store(day, Ordering::Relaxed);
            work::show_work(&self.qt_thread(), &shared);
        }
        // A code your phone let through, told here once (`phonemsgs::tell_codes`), off the window's thread.
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("phone-codes", move || crate::phonemsgs::tell_codes(&hours_kept));
        // Invoices stay with the computer that makes them: its claim renewed,
        // off the window's thread (it reads and writes the sharing folder).
        let shared_invoices = self.shared();
        crate::spawn_named("invoices-claim", move || crate::projects::keep_invoices(&shared_invoices));
        // What sites notified, gathered at the times you set.
        crate::sites::gather_tick(&self.qt_thread(), &self.shared());
        // Your sites' own icons, when missing or a week old.
        crate::sites::favicon_tick(&self.qt_thread());
        // The people's pictures the mail's rows are waiting for.
        crate::faces::tick(&self.qt_thread(), &self.shared());
        // The calendars subscribed by their address: when Sioul opens, then each at its time.
        crate::subscriptions::tick(&self.qt_thread(), &self.shared());
        // The series that pause: kept up to date when your vacations or holidays change, and each day.
        crate::series::tick(&self.qt_thread(), &self.shared());
        // Dates coming: told once each.
        crate::remind::tick(&self.shared().hours);
        // What waited (nobody at the computer, a pause, do-not-disturb), told now if it may come.
        crate::tell::again(&self.shared().hours);
        // Mail that waited for its time, told when the time begins (docs/porch.md, "Notifications").
        crate::mailnote::tick_in_window(&self.shared().hours, crate::mailnote::Window { active: self.shared().active.load(Ordering::Relaxed) });
        // The end of the work day, said once (docs/reviews.md).
        crate::reviews::tick(&self.shared());
        // The books' thresholds, each step said once on one device (docs/projects.md, "The books").
        crate::books::tick(&self.shared());
        // Files from sites answered before the last close, put in Downloads at this start.
        #[cfg(not(target_os = "android"))]
        crate::downloads::tell_rescued(&self.qt_thread(), &self.shared());
        // Paper letters scanned: read, to wait for the Porch.
        crate::letters::tick(&self.qt_thread(), &self.shared());
        // The weather follows the hours; fetched again when half an hour old.
        update_weather(&self.qt_thread(), &self.shared());
        // What now is for, made again off the window's thread and shown when made, with what
        // follows a change of the time: Mail's ticks settled, the budgets', the mailbox's and
        // the pages' filters (`nowkept::minute`).
        crate::nowkept::minute(&self.qt_thread(), &self.shared());
    }

    fn work_a_while(self: Pin<&mut Self>, minutes: i32) {
        // « Je travaille » for so many minutes (`statements::say_work`): Free time ends, with Undo.
        let _ = crate::pauses::say_work(self, &minutes.max(1).to_string());
    }

    pub(crate) fn done_for_the_day(mut self: Pin<&mut Self>) -> QString {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let closed = work::closing(&shared);
        let path = sioul_core::quiet::Overrides::default_path();
        let previous = sioul_core::quiet::Overrides::load(&path);
        let mut next = previous.clone();
        // "A little longer" and "Work now" end with the day (review F6).
        sioul_core::pause::close_day(&mut next, closed.back.timestamp().as_second(), sioul_core::zone::now().timestamp().as_second());
        next.first_step = Some(closed.first.text.clone()).filter(|s| !s.is_empty());
        next.first_step_task = Some(closed.first.uid.clone()).filter(|s| !s.is_empty());
        next.first_step_day = Some(closed.back.date());
        if let Err(e) = next.save(&path) {
            self.as_mut().set_status(QString::from(&e));
            return QString::default();
        }
        // A session running stops here, and counts.
        if sioul_core::timelog::running().is_some() {
            work::focus_stop(&qt, &shared, false, "", "");
        }
        let screen = json(&closed.closing);
        mail::rest(&qt, &shared, previous, next, serde_json::from_str::<serde_json::Value>(&screen).ok().and_then(|v| v["put_away"].as_str().map(str::to_string)).unwrap_or_default());
        crate::nowkept::ask(&qt, &shared);
        show(&qt, &shared);
        work::show_work(&qt, &shared);
        QString::from(&screen)
    }

    fn day_review(&self, kind: &QString) -> QString {
        QString::from(&crate::reviews::view(&self.shared().hours, &kind.to_string()))
    }

    fn close_review(self: Pin<&mut Self>, kind: &QString, date: &QString, felt: &QString, mix: &QString, memo: &QString) -> QString {
        crate::reviews::close(self, &kind.to_string(), &date.to_string(), &felt.to_string(), &mix.to_string(), &memo.to_string())
    }

    fn day_review_line(&self, date: &QString) -> QString {
        QString::from(&crate::reviews::line(&self.shared().hours, &date.to_string()))
    }

    fn set_first_step(self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string().trim().to_string();
        self.change_overrides(|o| {
            if o.first_step.as_deref() != Some(text.as_str()) {
                // Your own words: the task it named may not be the one any more.
                o.first_step_task = None;
                o.first_step = Some(text).filter(|t| !t.is_empty());
            }
        });
    }

    fn clear_first_step(self: Pin<&mut Self>) {
        self.change_overrides(|o| {
            o.first_step = None;
            o.first_step_task = None;
        });
    }

    fn usual_hours(self: Pin<&mut Self>) {
        crate::pauses::back_to_plan(self);
    }

    fn refresh_lists(&self) {
        crate::pim::refresh_lists(&self.shared());
    }

    fn work_now(self: Pin<&mut Self>) {
        crate::pauses::work_now(self);
    }

    fn say_work(self: Pin<&mut Self>, length: &QString) -> QString {
        crate::pauses::say_work(self, &length.to_string())
    }

    fn work_until_tonight(self: Pin<&mut Self>) {
        let _ = crate::pauses::say_work(self, "tonight");
    }

    fn set_free_time(self: Pin<&mut Self>, on: bool) -> QString {
        crate::pauses::set_free(self, on)
    }

    fn keep_usual_end(self: Pin<&mut Self>) {
        crate::pauses::keep_usual_end(self);
    }

    fn set_free_nothing(self: Pin<&mut Self>, on: bool) {
        crate::pauses::set_free_nothing(self, on);
    }

    fn pause_now(self: Pin<&mut Self>) {
        crate::pauses::press(self);
    }

    fn eat_now(self: Pin<&mut Self>, key: &QString) -> QString {
        let (qt, shared, key) = (self.qt_thread(), self.shared(), key.to_string());
        // The days' file is written on a thread of its own, never the window's (the owner's rule of 15 December 2026).
        crate::spawn_named("backend", move || crate::health::need_said(&qt, &shared, "eat", &key));
        QString::default()
    }

    fn done_eating(self: Pin<&mut Self>) -> QString {
        let (qt, shared) = (self.qt_thread(), self.shared());
        crate::spawn_named("backend", move || crate::health::need_said(&qt, &shared, "finished", ""));
        QString::default()
    }

    fn set_task_meal(self: Pin<&mut Self>, uid: &QString, key: &QString, on: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (uid, key, on) = (uid.to_string(), key.to_string(), on.to_string());
        // The task's file written on a thread of its own, never the window's (the owner's rule of 15 December 2026).
        crate::spawn_named("backend", move || crate::work::set_task_meal(&qt, &shared, &uid, &key, &on));
    }

    fn cook_for(self: Pin<&mut Self>, day: &QString, key: &QString, name: &QString, line: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (day, key, name, line) = (day.to_string(), key.to_string(), name.to_string(), line.to_string());
        // The task's file written on a thread of its own, never the window's (the owner's rule of 15 December 2026).
        crate::spawn_named("backend", move || crate::work::cook_for(&qt, &shared, &day, &key, &name, &line));
    }

    fn say_need(self: Pin<&mut Self>, action: &QString, key: &QString) {
        let (qt, shared, action, key) = (self.qt_thread(), self.shared(), action.to_string(), key.to_string());
        crate::spawn_named("backend", move || crate::health::need_said(&qt, &shared, &action, &key));
    }

    fn sleep_noted_act(self: Pin<&mut Self>, args: &QString) {
        crate::sleepnoted::act(&self.qt_thread(), &self.shared(), &args.to_string());
    }

    fn come_back(self: Pin<&mut Self>) -> QString {
        crate::pauses::come_back(self)
    }

    fn lighten_tomorrow(self: Pin<&mut Self>) {
        crate::pauses::lighten_tomorrow(self);
    }

    fn forget_pause(self: Pin<&mut Self>) {
        crate::pauses::forget(self);
    }

    fn pause_screen(&self) -> QString {
        QString::from(&crate::pauses::screen())
    }

    fn pause_setup(&self) -> QString {
        QString::from(&crate::pauses::setup())
    }

    fn open_dnd(&self, key: &QString) {
        crate::dnd::open(&key.to_string());
    }

    fn dnd_toggle(self: Pin<&mut Self>, on: bool, minutes: i32) {
        crate::everywhere::toggle(self, on, minutes);
    }

    fn reach_choose(self: Pin<&mut Self>, state: &QString, length: &QString) {
        crate::everywhere::choose(self, &state.to_string(), &length.to_string());
    }

    fn let_phone_through(self: Pin<&mut Self>) {
        crate::everywhere::let_through(self);
    }

    fn let_everything_through(self: Pin<&mut Self>, on: bool, minutes: i32) {
        // Written, applied here at once (Sioul's own quiet off), the status line again and your
        // other devices told, all off the window's thread: the switch's table may be sealed
        // (docs/store.md, "Threads").
        // Its time taken here, in the order of the presses: a later press is never undone by an earlier
        // one whose thread came second (`everywhere::through_here`).
        let pressed = jiff::Timestamp::now().as_millisecond();
        let (qt, shared) = (self.qt_thread(), self.shared());
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            if let Err(e) = crate::everywhere::through_here(on, (minutes > 0).then_some(i64::from(minutes)), pressed) {
                let _ = qt.queue(move |mut sioul| sioul.as_mut().set_status(QString::from(&e)));
                return;
            }
            crate::everywhere::apply(&hours_kept);
            crate::nowkept::ask(&qt, &shared);
            crate::share::exchange(&qt, &shared);
        });
    }

    fn dnd_setup(&self) -> QString {
        QString::from(&crate::everywhere::setup())
    }

    fn dnd_change(self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {
        let (answer, changed) = crate::everywhere::change(&self.shared().hours, &verb.to_string(), &json.to_string());
        // The list or a shared setting changed: your other devices told at once, and the Porch
        // made again here, which reads « Always through » (`compute`): the exchange sends and
        // writes nothing here, so it asks no views (review 46, R46-3).
        if changed {
            let (qt, shared) = (self.qt_thread(), self.shared());
            show(&qt, &shared);
            crate::share::exchange(&qt, &shared);
        }
        QString::from(&answer)
    }

    fn app_notes_setup(&self) -> QString {
        QString::from(&crate::appnotes::setup())
    }

    fn app_notes_change(&self, verb: &QString, json: &QString) -> QString {
        QString::from(&crate::appnotes::change(&verb.to_string(), &json.to_string()))
    }

    fn calls_through(mut self: Pin<&mut Self>, on: bool, minutes: i32) {
        if let Err(e) = crate::calls::press(on, minutes) {
            self.as_mut().set_status(QString::from(&e));
            return;
        }
        // The phone's table at once, the status line again, your other devices told.
        let (qt, shared) = (self.qt_thread(), self.shared());
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            crate::calls::refresh(&hours_kept, true);
            crate::nowkept::ask(&qt, &shared);
            crate::share::exchange(&qt, &shared);
        });
    }

    fn calls_view(&self) -> QString {
        QString::from(&crate::calls::view(&self.shared().hours))
    }

    fn calls_action(self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {
        QString::from(&calls_act_made(&self.qt_thread(), &self.shared(), &verb.to_string(), &json.to_string()))
    }

    fn calls_act(self: Pin<&mut Self>, token: &QString, verb: &QString, json: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (token, verb, json) = (token.to_string(), verb.to_string(), json.to_string());
        crate::spawn_named("calls-act", move || {
            let answer = calls_act_made(&qt, &shared, &verb, &json);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().calls_acted(QString::from(&token), QString::from(&answer)));
        });
    }

    fn calls_setup(&self) -> QString {
        QString::from(&crate::calls::setup(&self.shared().hours))
    }

    fn phone_messages(self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {
        let (answer, shared) = crate::phonemsgs::call(&self.shared().hours, &verb.to_string(), &json.to_string());
        // Seen, a number blocked, the part switched: your other devices told at once.
        if shared {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&answer)
    }

    fn notices(self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {
        let (qt, shared) = (self.qt_thread(), self.shared());
        QString::from(&notices_said(&qt, &shared, &verb.to_string(), &json.to_string()))
    }

    // texts: SMS phase (b).
    fn texts(self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {
        let (answer, shared) = crate::texts::call(&self.shared().hours, &verb.to_string(), &json.to_string());
        // A text to send, the part switched: your phone told at once.
        if shared {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&answer)
    }

    fn reaches_view(&self) -> QString {
        QString::from(&crate::reaches::view(&self.shared().hours, self.shared().realtime.load(Ordering::Relaxed)))
    }

    fn reach_talk(mut self: Pin<&mut Self>, verb: &QString, key: &QString) -> QString {
        let key = key.to_string();
        let said = match verb.to_string().as_str() {
            "now" => crate::appnotes::release_talk(&key),
            "then" => crate::appnotes::let_talk_then(&self.shared().hours, &key),
            _ => String::new(),
        };
        if !said.is_empty() {
            self.as_mut().set_status(QString::from(&said));
        }
        QString::from(&said)
    }

    fn reach_card(&self) -> QString {
        QString::from(&crate::reaches::now_card(&self.shared().hours))
    }

    fn reaches_act(mut self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {
        let (answer, changed) = crate::reaches::act(&verb.to_string(), &json.to_string());
        if let Some(changed) = changed {
            let (qt, shared) = (self.qt_thread(), self.shared());
            // Undo in the status line: the stores put back as they were, and every page shown again.
            mail::offer_back(&qt, &shared, changed.line, move |qt, _shared| {
                let problem = crate::reaches::undo(&changed.kept);
                let _ = qt.queue(|mut sioul| sioul.as_mut().attention_changed());
                problem
            });
            self.as_mut().attention_changed();
        }
        QString::from(&answer)
    }

    fn person_sheet(&self, key: &QString, addresses: &QString) -> QString {
        QString::from(&crate::reaches::person(&key.to_string(), &addresses.to_string()))
    }

    fn person_sheet_change(mut self: Pin<&mut Self>, key: &QString, addresses: &QString, verb: &QString, value: &QString) -> QString {
        let (key, addresses, verb, value) = (key.to_string(), addresses.to_string(), verb.to_string(), value.to_string());
        // Blocking someone from their sheet: one click, and Undo for ten seconds (decided
        // 26 November 2026), which puts their lists and Always through back as they were.
        let before = (verb == "list" && value == "blocked").then(|| crate::reaches::BlockUndo::before(&key, &addresses));
        let answer = crate::reaches::person_change(&self.shared().hours, &key, &addresses, &verb, &value);
        let line = serde_json::from_str::<serde_json::Value>(&answer).ok().and_then(|a| a["line"].as_str().map(str::to_string)).unwrap_or_default();
        let (qt, shared) = (self.qt_thread(), self.shared());
        match before {
            Some(before) if !line.is_empty() => {
                let undo = before.taken();
                crate::mail::offer_back(&qt, &shared, line, move |qt, shared| {
                    let problem = undo.put_back();
                    let hours_kept = shared.hours.clone();
                    // An open sheet follows, whatever the status line says then (review R4).
                    let _ = qt.queue(|mut sioul| sioul.as_mut().person_put_back());
                    show(qt, shared);
                    pim::show_pim(qt, shared);
                    let (qt, shared) = (qt.clone(), Arc::clone(shared));
                    crate::spawn_named("backend", move || {
                        crate::calls::refresh(&hours_kept, true);
                        crate::everywhere::apply(&hours_kept);
                        crate::share::exchange(&qt, &shared);
                    });
                    problem
                });
            }
            _ if !line.is_empty() => self.as_mut().set_status(QString::from(&line)),
            _ => {}
        }
        // The lists and the Always through list travel: your other devices told, the pages shown again.
        show(&qt, &shared);
        pim::show_pim(&qt, &shared);
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            crate::calls::refresh(&hours_kept, true);
            crate::everywhere::apply(&hours_kept);
            crate::share::exchange(&qt, &shared);
        });
        QString::from(&answer)
    }

    /// The matrix changed (Settings ▸ What reaches you): the phone's calls'
    /// table and its modes made again, the status line, the pages shown
    /// again, your other devices told.
    fn attention_changed(self: Pin<&mut Self>) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        crate::nowkept::ask(&qt, &shared);
        show(&qt, &shared);
        work::show_work(&qt, &shared);
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            crate::calls::refresh(&hours_kept, true);
            crate::everywhere::apply(&hours_kept);
            crate::share::exchange(&qt, &shared);
        });
    }

    fn calls_setup_change(self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {
        QString::from(&crate::calls::setup_change(&self.shared().hours, &verb.to_string(), &json.to_string()))
    }

    /// The overrides changed, then every page shown again for the time it is.
    fn change_overrides(mut self: Pin<&mut Self>, change: impl FnOnce(&mut sioul_core::quiet::Overrides)) {
        let path = sioul_core::quiet::Overrides::default_path();
        let mut overrides = sioul_core::quiet::Overrides::load(&path);
        change(&mut overrides);
        // What the status line said of the time before is old news now.
        let said = state_saved(&path, overrides.save(&path), String::new());
        self.as_mut().set_status(QString::from(&said));
        let (qt, shared) = (self.qt_thread(), self.shared());
        crate::nowkept::ask(&qt, &shared);
        show(&qt, &shared);
        work::show_work(&qt, &shared);
    }

    fn project_rows(&self) -> QString {
        QString::from(&crate::projects::rows(&self.shared()))
    }

    fn projects_page(&self) -> QString {
        QString::from(&crate::projects::page_rows(&self.shared()))
    }

    fn tick_project_areas(self: Pin<&mut Self>, areas: &QString) {
        // What now is for as kept (`nowkept`): never made on the window's thread.
        let (areas, stamp) = (areas.to_string(), sioul_core::zone::now().timestamp().as_second());
        crate::nowkept::with_mode(&self.shared(), move |mode| crate::projects::tick_areas(&areas, mode, stamp));
    }

    fn project_areas_as_hours(self: Pin<&mut Self>) {
        crate::projects::areas_as_hours();
    }

    fn project_page(&self, id: &QString) -> QString {
        QString::from(&crate::projects::page(&self.shared(), &id.to_string()))
    }

    fn show_projects_page(self: Pin<&mut Self>, open: &QString) {
        let shared = self.shared();
        if let Ok(mut asked) = shared.projects_asked.lock() {
            *asked = open.to_string();
        }
        crate::projects::show_page(&self.qt_thread(), &shared);
    }

    // The Extensions page's acts run on the page's own ordered line (`extension_choices`), never on
    // the window's thread: each reads or writes files (the state, the settings, the lists), and a
    // Trust then a Forget pressed in a breath are written as pressed.
    fn extensions_page(self: Pin<&mut Self>) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        shared.extension_choices.ask(move || crate::extensions::page(&qt));
    }

    fn extension_enable(self: Pin<&mut Self>, id: &QString) {
        crate::extensions::enable(&self.qt_thread(), &id.to_string());
    }

    fn extension_sign_in(self: Pin<&mut Self>, id: &QString, choice: &QString) {
        let choice = choice.to_string();
        crate::extensions::sign_in(&self.qt_thread(), &id.to_string(), (!choice.is_empty()).then_some(choice));
    }

    fn extension_disable(self: Pin<&mut Self>, id: &QString) {
        let (qt, shared, id) = (self.qt_thread(), self.shared(), id.to_string());
        shared.extension_choices.ask(move || crate::extensions::disable(&qt, &id));
    }

    fn extension_remove(self: Pin<&mut Self>, id: &QString, keep_agendas: bool) {
        crate::extensions::remove(&self.qt_thread(), &id.to_string(), keep_agendas);
    }

    fn extension_accept(self: Pin<&mut Self>, id: &QString) {
        crate::extensions::accept(&self.qt_thread(), &id.to_string());
    }

    fn extension_calendar(self: Pin<&mut Self>, id: &QString, agenda: &QString, choice: &QString) {
        crate::extensions::choose_calendar(&self.qt_thread(), &self.shared(), &id.to_string(), &agenda.to_string(), &choice.to_string());
    }

    fn extension_book(self: Pin<&mut Self>, id: &QString, set: &QString, choice: &QString) {
        crate::extensions::choose_book(&self.qt_thread(), &self.shared(), &id.to_string(), &set.to_string(), &choice.to_string());
    }

    fn extension_clients(self: Pin<&mut Self>, id: &QString, set: &QString, mine: bool) {
        crate::extensions::choose_clients(&self.qt_thread(), &self.shared(), &id.to_string(), &set.to_string(), mine);
    }

    fn extension_list(self: Pin<&mut Self>, id: &QString, set: &QString, choice: &QString) {
        crate::extensions::choose_list(&self.qt_thread(), &self.shared(), &id.to_string(), &set.to_string(), &choice.to_string());
    }

    fn extension_account(self: Pin<&mut Self>, id: &QString, set: &QString, choice: &QString) {
        crate::extensions::choose_account(&self.qt_thread(), &self.shared(), &id.to_string(), &set.to_string(), &choice.to_string());
    }

    fn sign_in_returned(self: Pin<&mut Self>, address: &QString) {
        crate::extensions::returned(&address.to_string());
    }

    fn sign_in_page_came(&self, host: &QString, milliseconds: i32, came: bool) {
        use sioul_core::connections::{Line, Log};
        let line = Line { ms: u64::try_from(milliseconds).unwrap_or(0), ..Line::new("sign-in-page").asked("GET").at_host(&host.to_string()) };
        let line = if came { line } else { line.failed("network", "", &[]) };
        // The log's file is never touched on the window's thread.
        let _ = sioul_core::thread_names::spawn_named("connection-line", move || Log::here().write(line));
    }

    fn extension_credentials(self: Pin<&mut Self>, id: &QString, values: &QString) {
        crate::extensions::credentials_entered(&id.to_string(), &values.to_string());
    }

    fn extension_log(&self, id: &QString) -> QString {
        QString::from(&crate::extensions::log_json(&id.to_string()))
    }

    fn extensions_read_list(self: Pin<&mut Self>) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        shared.extension_choices.ask(move || crate::extensions::read_again(&qt));
    }

    fn extensions_trust_source(self: Pin<&mut Self>, address: &QString) {
        let (qt, shared, address) = (self.qt_thread(), self.shared(), address.to_string());
        shared.extension_choices.ask(move || crate::extensions::trust_source(&qt, &address));
    }

    fn extensions_list_preview(self: Pin<&mut Self>, address: &QString) {
        let (qt, shared, address) = (self.qt_thread(), self.shared(), address.to_string());
        shared.extension_choices.ask(move || crate::extensions::preview_list(&qt, &address));
    }

    fn extensions_list_cancel(self: Pin<&mut Self>) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        shared.extension_choices.ask(move || crate::extensions::cancel_preview(&qt));
    }

    fn extensions_list_trust(self: Pin<&mut Self>, address: &QString) {
        let (qt, shared, address) = (self.qt_thread(), self.shared(), address.to_string());
        shared.extension_choices.ask(move || crate::extensions::trust_list(&qt, &address));
    }

    fn extensions_list_forget(self: Pin<&mut Self>, address: &QString) {
        let (qt, shared, address) = (self.qt_thread(), self.shared(), address.to_string());
        shared.extension_choices.ask(move || crate::extensions::forget_list(&qt, &address));
    }

    fn extension_update(self: Pin<&mut Self>, id: &QString) {
        crate::extensions::update(&self.qt_thread(), &id.to_string());
    }

    fn extensions_update_all(self: Pin<&mut Self>) {
        crate::extensions::update_all(&self.qt_thread());
    }

    fn show_time_page(self: Pin<&mut Self>, period: &QString, anchor: &QString, project: &QString) {
        let shared = self.shared();
        if let Ok(mut asked) = shared.time_asked.lock() {
            *asked = (period.to_string(), anchor.to_string(), project.to_string());
        }
        crate::projects::show_time(&self.qt_thread(), &shared);
    }

    fn stopped(&self) -> QString {
        QString::from(&crate::work::stopped(&self.shared()))
    }

    fn set_stopped(self: Pin<&mut Self>, text: &QString) -> QString {
        QString::from(&crate::work::set_stopped(&self.qt_thread(), &self.shared(), &text.to_string()))
    }

    fn task_choices(&self, keep: &QString) -> QString {
        QString::from(&crate::projects::task_choices(&self.shared(), &keep.to_string()))
    }

    fn take_invoices(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::projects::take_invoices(&self.shared()))
    }

    fn make_invoice(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::projects::make_invoice(&self.shared(), &id.to_string()))
    }

    fn invoices(&self, asked: &QString) -> QString {
        QString::from(&crate::invoices::list(&asked.to_string()))
    }

    fn invoice_draft(&self, id: &QString) -> QString {
        QString::from(&crate::invoices::draft(&self.shared(), &id.to_string()))
    }

    fn make_invoice_draft(&self, token: &QString, making: &QString) {
        let (qt, shared, token, making) = (self.qt_thread(), self.shared(), token.to_string(), making.to_string());
        let queue = shared.form_writes.clone();
        queue.put(
            "formwrites",
            Box::new(move || {
                // A draft whose making breaks is still answered, so that the button that asked it
                // is never left greyed (review 68 R68-N7).
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::invoices::new_draft(&shared, &making)))
                    .unwrap_or_else(|_| serde_json::json!({ "error": tr().text("task-save-failed-unknown", None) }).to_string());
                let _ = qt.queue(move |mut sioul| sioul.as_mut().invoice_draft_made(QString::from(&token), QString::from(&answer)));
            }),
        );
    }

    fn leave_invoice_draft(self: Pin<&mut Self>, id: &QString) {
        crate::invoices::leave_draft(&id.to_string());
    }

    fn invoice_draft_revision(&self, id: &QString) -> QString {
        QString::from(&sioul_core::invoice::draft_revision(&sioul_core::invoice::folder(), &id.to_string()))
    }

    fn read_amount(&self, text: &QString, currency: &QString) -> QString {
        QString::from(&crate::invoices::read_amount(&text.to_string(), &currency.to_string()))
    }

    fn change_invoice_draft(self: Pin<&mut Self>, id: &QString, change: &QString) -> QString {
        QString::from(&crate::invoices::change(&self.shared(), &id.to_string(), &change.to_string()))
    }

    fn set_invoice_client_traits(self: Pin<&mut Self>, id: &QString, kind: &QString, country: &QString) -> QString {
        QString::from(&crate::invoices::set_client_traits(&self.shared(), &id.to_string(), &kind.to_string(), &country.to_string()))
    }

    fn discard_invoice_draft(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::invoices::discard(&self.qt_thread(), &self.shared(), &id.to_string()))
    }

    fn issue_invoice_draft(self: Pin<&mut Self>, id: &QString, revision: &QString) -> QString {
        QString::from(&crate::invoices::issue(&self.qt_thread(), &self.shared(), &id.to_string(), &revision.to_string()))
    }

    fn put_back_invoice_time(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::invoices::put_back(&self.shared(), &id.to_string()))
    }

    fn read_number(&self, text: &QString) -> QString {
        QString::from(&crate::invoices::read_number(&text.to_string()))
    }

    fn invoice_shown(&self, number: &QString) -> QString {
        QString::from(&crate::invoices::show(&number.to_string()))
    }

    fn external_invoice_shown(&self, address: &QString) -> QString {
        QString::from(&crate::invoices::external_shown(&self.shared(), &address.to_string()))
    }

    fn external_invoice_file(&self, address: &QString) -> QString {
        QString::from(&crate::invoices::external_file(&self.shared(), &address.to_string()))
    }

    fn external_invoice_act(self: Pin<&mut Self>, address: &QString, act: &QString) -> QString {
        QString::from(&crate::invoices::external_act(&self.qt_thread(), &self.shared(), &address.to_string(), &act.to_string()))
    }

    fn pay_invoice(self: Pin<&mut Self>, number: &QString, paying: &QString) -> QString {
        QString::from(&crate::invoices::pay(&self.qt_thread(), &self.shared(), &number.to_string(), &paying.to_string()))
    }

    fn payment_reached(self: Pin<&mut Self>, number: &QString, payment: &QString, amount: f64) -> QString {
        QString::from(&crate::invoices::payment_reached(&self.qt_thread(), &self.shared(), &number.to_string(), &payment.to_string(), amount))
    }

    fn credit_invoice(self: Pin<&mut Self>, number: &QString, lines: &QString) -> QString {
        QString::from(&crate::invoices::credit(&self.shared(), &number.to_string(), &lines.to_string()))
    }

    fn final_invoice(self: Pin<&mut Self>, number: &QString) -> QString {
        QString::from(&crate::invoices::final_of(&self.shared(), &number.to_string()))
    }

    fn write_invoice_mail(&self, number: &QString) -> QString {
        QString::from(&crate::invoices::write_mail(&self.shared(), &number.to_string()))
    }

    fn invoice_settings(&self) -> QString {
        QString::from(&crate::invoices::settings_view())
    }

    fn set_invoice_setting(self: Pin<&mut Self>, key: &QString, value: &QString) -> QString {
        QString::from(&crate::invoices::set_setting(&self.qt_thread(), &self.shared(), &key.to_string(), &value.to_string()))
    }

    fn set_declared(self: Pin<&mut Self>, key: &QString, on: bool) -> QString {
        QString::from(&crate::invoices::declared(&self.qt_thread(), &self.shared(), &key.to_string(), on))
    }

    fn invoice_again(&self, number: &QString) -> QString {
        QString::from(&crate::projects::invoice_again(&number.to_string()))
    }

    fn make_linked(self: Pin<&mut Self>, kind: &QString, from: &QString, key: &QString, start: f64) -> QString {
        QString::from(&work::make_linked(&self.qt_thread(), &self.shared(), &kind.to_string(), &from.to_string(), &key.to_string(), start))
    }

    fn add_offers(&self, source: &QString) -> QString {
        QString::from(&work::add_offers(&self.shared(), &source.to_string()))
    }

    fn add_fill(&self, kind: &QString, source: &QString) -> QString {
        QString::from(&work::add_fill(&self.shared(), &kind.to_string(), &source.to_string()))
    }

    fn task_from_mail(self: Pin<&mut Self>, key: &QString) -> QString {
        QString::from(&work::task_from_mail(&self.qt_thread(), &self.shared(), &key.to_string()))
    }

    fn note_from_mail(self: Pin<&mut Self>, key: &QString) -> QString {
        QString::from(&work::note_from_mail(&self.qt_thread(), &self.shared(), &key.to_string()))
    }

    fn note_from_event(self: Pin<&mut Self>, key: &QString, start: f64) -> QString {
        QString::from(&work::note_from_event(&self.qt_thread(), &self.shared(), &key.to_string(), start))
    }

    fn task_from_event(self: Pin<&mut Self>, key: &QString, start: f64) -> QString {
        QString::from(&work::task_from_event(&self.qt_thread(), &self.shared(), &key.to_string(), start))
    }

    fn task_from_line(self: Pin<&mut Self>, path: &QString, line: i32) -> QString {
        QString::from(&work::task_from_line(&self.qt_thread(), &self.shared(), &path.to_string(), line))
    }

    fn draft_for_task(self: Pin<&mut Self>, uid: &QString) -> QString {
        QString::from(&work::draft_for_task(&self.qt_thread(), &self.shared(), &uid.to_string()))
    }

    fn mail_note(self: Pin<&mut Self>, path: &QString) -> QString {
        QString::from(&work::mail_note(&self.qt_thread(), &self.shared(), &path.to_string()))
    }

    fn settings(&self, view: &QString) -> QString {
        QString::from(&settings_rows(&self.shared(), &view.to_string()))
    }

    fn setting_page(&self, key: &QString) -> QString {
        // What was last found for this key, at once; never a read of the configuration here.
        let found = crate::asked::ask(&self.qt_thread(), "setting-page", &key.to_string(), Arc::new({
            let key = key.to_string();
            move || setting_page_of(&key)
        }));
        QString::from(&found)
    }

    fn set_setting(self: Pin<&mut Self>, key: &QString, value: &QString) -> QString {
        self.change_setting(key, &QString::default(), value)
    }

    fn change_setting(mut self: Pin<&mut Self>, key: &QString, shown: &QString, value: &QString) -> QString {
        let key = key.to_string();
        // What the row showed: what its change is set over the files from (none: the value as sent).
        // One that does not read is refused, said: never the whole value written over what changed meanwhile.
        let shown: Option<config::SettingValue> = match Some(shown.to_string()).filter(|s| !s.is_empty()).map(|s| serde_json::from_str(&s)) {
            Some(Ok(shown)) => Some(shown),
            Some(Err(e)) => return QString::from(&format!("{key}: {e}")),
            None => None,
        };
        let raw = value.to_string();
        let value: config::SettingValue = match serde_json::from_str(&raw) {
            Ok(value) => value,
            Err(e) => return QString::from(&e.to_string()),
        };
        // A phone's notes in Documents: Android's access asked first, the switch turned on again once given.
        let access = self.files_access();
        if key == "notes_documents" && matches!(value, config::SettingValue::Bool(true)) && !access {
            self.as_mut().ask_files_access();
            return QString::from(&tr().text("notes-documents-no-access", None));
        }
        // What lives in the view's state alone, written by its own writer: at once, then said
        // written as every other change, so that a page showing it as asked lets it go.
        let told = {
            let (qt, key) = (self.qt_thread(), key.clone());
            move || {
                let _ = qt.queue(move |mut sioul| sioul.as_mut().setting_written(QString::from(&key), QString::default()));
            }
        };
        match (key.as_str(), &value) {
            ("passwords_shown", config::SettingValue::Bool(on)) => {
                work::set_view_flag(&self.shared(), "passwords-shown", *on);
                told();
                return QString::default();
            }
            ("home_card_details", config::SettingValue::Bool(on)) => {
                let shared = self.shared();
                work::set_view_flag(&shared, crate::homecard::PLAIN, !on);
                // The card reads the switch from the file (a dose's alarm draws it without the
                // window): written first, by the view's writer, then drawn, off this thread.
                let views = shared.view_writer.clone();
                let hours_kept = self.shared().hours.clone();
                crate::spawn_named("homecard", move || {
                    views.write_now();
                    views.wait_idle(std::time::Duration::from_secs(5));
                    crate::homecard::now(&hours_kept);
                });
                told();
                return QString::default();
            }
            _ => {}
        }
        // Every other change written by the settings' writer, in order, off this thread (io-threads
        // #5): the window never waits for the configuration's lock, its reading or its fsync. What
        // it changes is shown once written, a refusal said then (`write_setting`).
        let (qt, shared) = (self.qt_thread(), self.shared());
        shared.settings_writer.ask(crate::settingswriter::Order { key, shown, value, raw, access }, setting_work(&qt, &shared));
        QString::default()
    }

    fn forced_theme(&self) -> QString {
        QString::from(&std::env::var("SIOUL_THEME").unwrap_or_default())
    }

    fn follow_icons(&self, dark: bool, chosen: bool) {
        crate::desktop::follow(dark, chosen);
    }

    fn hand_back_memory(&self) {
        let shared = self.shared();
        // A round of pages let go asks once (PageKeeper.qml's `collect`); one asked while another
        // runs is the same round's: nothing more.
        if shared.handing_back.swap(true, Ordering::SeqCst) {
            return;
        }
        crate::spawn_named("memory", move || {
            crate::perf::hand_back();
            shared.handing_back.store(false, Ordering::SeqCst);
        });
    }

    fn plain_notice(&self, title: &QString, body: &QString) {
        // A tray that shows no message: the notice it was given posted as it was decided.
        let (title, body) = (title.to_string(), body.to_string());
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || crate::tell::plain(&hours_kept, &title, &body));
    }

    fn copy_text(&self, text: &QString) -> bool {
        let text = text.to_string();
        // SAFETY: cpp/clipboard.cpp reads `length` bytes at `text`, which lives through the call; the window's thread calls it.
        unsafe { crate::sioul_copy_text(text.as_ptr().cast(), text.len()) }
    }

    fn crash_report(&self) -> QString {
        QString::from(&crate::crash::report_json())
    }

    fn crash_report_seen(&self) {
        crate::crash::seen();
    }

    fn crash_place(&self, page: &QString) {
        crate::crash::page(&page.to_string());
    }

    fn set_realtime_mode(mut self: Pin<&mut Self>, on: bool) {
        let shared = self.shared();
        // Ticked: until the hours it is ticked in end, as Reachable (`follow_realtime`).
        let now = sioul_core::zone::now();
        let until = if on { crate::everywhere::realtime_ends(&self.shared().hours, &now) } else { 0 };
        shared.realtime_until.store(until, Ordering::Relaxed);
        if let Ok(mut hours) = shared.realtime_hours.lock() {
            *hours = if on { crate::everywhere::realtime_hours(&self.shared().hours, &now) } else { String::new() };
        }
        shared.realtime.store(on, Ordering::Relaxed);
        update_paces(&shared);
        self.as_mut().set_realtime(on);
        let line = if on {
            let mut args = sioul_core::i18n::args();
            // Said: the hours' end, when they end before its latest.
            let stamp = now.timestamp().as_second();
            let ends = crate::hours::mode_at(&self.shared().hours, &now).until.map(|u| u.timestamp().as_second()).filter(|u| *u > stamp).map_or(until, |u| u.min(until));
            args.set("time", jiff::Timestamp::from_second(ends).map(|at| at.to_zoned(sioul_core::zone::current()).strftime("%H:%M").to_string()).unwrap_or_default());
            tr().text("realtime-on", Some(&args))
        } else {
            tr().text("realtime-off", None)
        };
        self.as_mut().set_status(QString::from(&line));
        show(&self.qt_thread(), &shared);
    }

    fn zone_offset(&self, seconds: f64) -> f64 {
        #[allow(clippy::cast_possible_truncation)]
        let Ok(at) = jiff::Timestamp::from_second(seconds as i64) else { return 0.0 };
        f64::from(sioul_core::zone::current().to_offset(at).seconds()) * 1000.0
    }

    fn wall_instant(&self, wall: &QString, clock: &QString) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        sioul_core::agenda::instant_on(&wall.to_string(), &clock.to_string(), &sioul_core::zone::current()).map_or(f64::NAN, |at| at as f64)
    }

    fn zone_name(&self) -> QString {
        QString::from(&sioul_core::zone::name_of(&sioul_core::zone::current(), jiff::Timestamp::now()))
    }

    fn clock_line(&self, start: &QString, end: &QString, clock: &QString) -> QString {
        QString::from(&sioul_core::agenda::clock_line(&start.to_string(), &end.to_string(), &clock.to_string(), &sioul_core::zone::current(), tr()))
    }

    fn for_you_falls(&self, start: &QString, end: &QString, clock: &QString) -> QString {
        let zone = sioul_core::zone::current();
        let own = sioul_core::agenda::clock_zone(&clock.to_string()).unwrap_or_else(|| zone.clone());
        let changes = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path()).for_you;
        QString::from(&sioul_core::for_you::falls_line(&load_config().for_you, &changes, &start.to_string(), &end.to_string(), &own, &zone, tr()))
    }

    fn zone_names(&self, query: &QString) -> QString {
        QString::from(&serde_json::to_string(&sioul_core::zone::matching(&query.to_string(), 12)).unwrap_or_default())
    }

    fn recents_picture(&self, shown: bool) {
        #[cfg(target_os = "android")]
        // SAFETY: a boolean; the bridge goes to Android's main thread itself.
        unsafe {
            sioul_android_recents_picture(shown)
        };
        #[cfg(not(target_os = "android"))]
        let _ = shown;
    }

    fn is_errand(&self, uid: &QString) -> bool {
        work::loaded_known(&self.shared()).is_some_and(|loaded| work::errand_among(&loaded.tasks, &uid.to_string()))
    }

    fn grab_phone(&self) -> bool {
        std::env::var_os("SIOUL_GRAB_PHONE").is_some()
    }

    fn ask(&self, kind: &QString, json: &QString) -> QString {
        self.ask_as(kind, json, false)
    }

    fn ask_said(&self, kind: &QString, json: &QString) -> QString {
        self.ask_as(kind, json, true)
    }

    fn ask_as(&self, kind: &QString, json: &QString, said: bool) -> QString {
        let (kind, json) = (kind.to_string(), json.to_string());
        let hours_kept = self.shared().hours.clone();
        let work: crate::asked::Work = match kind.as_str() {
            "notices-view" => Arc::new(move || crate::notices::view(&hours_kept).to_string()),
            // The Porch's agenda section (`notices::agenda_rows`: the calendars' marks read, the
            // words said read, the old ones forgotten once a day), by the overlaps it is given;
            // read in a binding on the window's thread, at each minute, before.
            "notices-agenda" => {
                let (qt, shared, overlaps) = (self.qt_thread(), self.shared(), json.clone());
                Arc::new(move || crate::notices::call(&qt, &shared, "agenda", &overlaps).0)
            }
            "calls-view" => Arc::new(move || crate::calls::view(&hours_kept)),
            "phone-messages-view" => Arc::new(move || crate::phonemsgs::view(&hours_kept)),
            // Accounts' quiet line "did not reach its server": the lines each account holds, counted.
            "refused-counts" => Arc::new(crate::refused::counts_json),
            // Settings ▸ Problems: every device's list, and a report to copy (`issues`).
            "issues" => {
                let asked = json.clone();
                Arc::new(move || crate::issues::view(&asked))
            }
            "issues-report" => Arc::new(crate::issues::report),
            // What agents changed these 30 days, from Settings ▸ AI agents (AgentChangesPopup.qml).
            "agent-changes" => Arc::new(crate::agents::changes_json),
            // The last connections, from the status line and Settings ▸ Problems (ConnectionsPopup.qml).
            "connections" => Arc::new(|| {
                use sioul_core::connections::{Asked, Log, SHOWN, shown};
                shown(tr(), &Log::here().rows(&Asked { most: SHOWN, ..Asked::default() })).to_string()
            }),
            // A budget's detail, by {id, anchor, step} (BudgetDetail.qml).
            "budget-detail" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let text = move |key: &str| asked[key].as_str().unwrap_or_default().to_string();
                let (id, anchor, step) = (text("id"), text("anchor"), text("step"));
                Arc::new(move || budget_detail_view(&id, &anchor, &step))
            }
            // The Texts page's list and conversation: the phones' logs read and opened whole
            // (megabytes each), which the window's thread read at every start (perf, 16 December 2026).
            "texts-view" | "texts-conversation" => {
                let (verb, asked) = (kind.trim_start_matches("texts-").to_string(), json.clone());
                let hours_kept = self.shared().hours.clone();
                Arc::new(move || crate::texts::call(&hours_kept, &verb, &asked).0)
            }
            // A contact's conversations, by the numbers of their card (ContactBlock.qml).
            "contact-texts" => {
                let asked = json.clone();
                Arc::new(move || crate::texts::of_contact(&asked))
            }
            // The conversation a link's text is in (TextsDoor.qml).
            "text-talk" => {
                let asked = json.clone();
                Arc::new(move || crate::texts::talk_of(&asked))
            }
            // What each text of the conversation open is tied to: every tie the things hold
            // walked, then the tie index, at each open and each change of ties (TextsPage.qml).
            "text-ties" => {
                let (shared, addresses) = (self.shared(), json.clone());
                Arc::new(move || work::text_ties(&shared, &addresses))
            }
            "holder-questions" => Arc::new(crate::children::questions),
            // Where a setting lives, by its key (SettingDoor.qml): its page's name, or "settings"
            // (never "", which says "not known yet"); the configuration read here, not on the
            // window's thread (`setting_page` read it there).
            "setting-page" => {
                let key = json.clone();
                Arc::new(move || setting_page_of(&key))
            }
            "rules-view" => {
                let shared = self.shared();
                Arc::new(move || crate::wiring::view(&shared))
            }
            // Every setting by its names, for the palette (CommandPalette.qml): their words and their
            // page, never a value.
            "named-settings" => Arc::new(named_settings),
            // What Settings and the pages' ⚙ read (issue #4): every task list, the keyring,
            // the sealed files; each held the window while it waited (Asked.qml).
            _ if kind.starts_with("settings-") => {
                let (shared, view) = (self.shared(), kind["settings-".len()..].to_string());
                Arc::new(move || settings_rows(&shared, &view))
            }
            "accounts" => {
                let shared = self.shared();
                Arc::new(move || accounts_view(&shared))
            }
            "devices" => Arc::new(move || crate::share::devices(&hours_kept)),
            "share-status" => {
                let folder = json.clone();
                Arc::new(move || crate::share::status(&folder))
            }
            "share-candidates" => Arc::new(|| crate::backend::json(&crate::share::candidates())),
            "reaches-view" => {
                let realtime = self.shared().realtime.load(Ordering::Relaxed);
                let hours_kept = self.shared().hours.clone();
                Arc::new(move || crate::reaches::view(&hours_kept, realtime))
            }
            "app-notes-setup" => Arc::new(crate::appnotes::setup),
            "agendas-setup" => {
                let (qt, shared) = (self.qt_thread(), self.shared());
                Arc::new(move || {
                    crate::together::owners_from_cards(&qt, &shared);
                    agendas_setup_view(&shared)
                })
            }
            // Remove…'s card: every item of the agenda read to count it (thousands, sealed).
            "agenda-removal" => {
                let place = json.clone();
                Arc::new(move || crate::servers::removal(&place))
            }
            "removed-copies" => Arc::new(crate::servers::copies),
            "message-start" => {
                let key = json.clone();
                Arc::new(move || message_start(&key))
            }
            // An event's card whole, by {key, start, moved} (EventCard.qml): its file, its
            // reminder, pairing, appointment, invitation and refused line, each a read the
            // window's thread made as the card opened (the event card's step 3).
            // A new event's card before its title makes it, by {day, hour, minutes, calendar}:
            // its times preset, its agenda, the agendas and categories its pills offer.
            "new-event" => {
                let (shared, asked) = (self.shared(), json.clone());
                Arc::new(move || crate::agenda::new_event_whole(&shared, &asked))
            }
            // « Trouver un moment… »: up to three times free for you and the people asked (`together::find_view`).
            "find-time" => {
                let (shared, asked) = (self.shared(), json.clone());
                Arc::new(move || crate::together::find_view(&shared, &asked))
            }
            // An agenda's « Roulement » (custody phase 1, `rotations::view`): its settings read here.
            "rotation-view" => {
                let asked = json.clone();
                Arc::new(move || crate::rotations::view(&asked))
            }
            // A contact card's « Disponibilités » and the agendas its « Lier à… » offers (`together::card_view`).
            "card-agendas" => {
                let (shared, asked) = (self.shared(), json.clone());
                Arc::new(move || crate::together::card_view(&shared, &asked))
            }
            // « La journée »: a day's page and the earlier written days (`daypage::view`).
            "day-page" => {
                let (shared, asked) = (self.shared(), json.clone());
                Arc::new(move || crate::daypage::view(&shared, &asked))
            }
            // The sheet « Préparer ce qu'il faut »: the things, their guests, the lists (`work::prepare_sheet`).
            "prepare-sheet" => {
                let (shared, asked) = (self.shared(), json.clone());
                Arc::new(move || work::prepare_sheet(&shared, &asked))
            }
            // What the page's two buttons would make of the words typed (`daypage::offers`).
            "day-offer" => {
                let (shared, asked) = (self.shared(), json.clone());
                Arc::new(move || crate::daypage::offers(&shared, &asked))
            }
            // A thing's side card whole, by {kind, id}, and a new one's, by {kind, fill} (`things`):
            // its record read here, never on the window's thread (side cards, step 2).
            "thing-card" => {
                let (asked, shared) = (json.clone(), self.shared());
                Arc::new(move || crate::things::card(&shared, &asked))
            }
            "new-thing" => {
                let (asked, shared) = (json.clone(), self.shared());
                Arc::new(move || crate::things::new_card(&shared, &asked))
            }
            // What moving a contact's card into another book would cost, asked before the move
            // ({key, book}: `contactcard::move_check`), as the page's chooser asked it.
            "contact-move" => {
                let asked = json.clone();
                Arc::new(move || crate::contactcard::move_check(&asked))
            }
            // Who an invoice may bill, by {query} (InvoiceEditor.qml's client field, as it is
            // typed): the profiles' file and the clients' store read here, never on the window's
            // thread, a client whose Delete waits left out (review 84 R84-7). [{ref, name, detail}].
            "invoice-clients" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let query = asked["query"].as_str().unwrap_or_default().to_string();
                let shared = self.shared();
                Arc::new(move || crate::invoices::client_choices(&shared, &query))
            }
            // A supply's stock, lots, planned tasks and history for its side card's block, by {id}
            // (`supplies::card`): the list, the movements and the tasks read here, never on the
            // window's thread (card-unity step 14). "null" for one gone.
            "supply-card" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let id = asked["id"].as_str().unwrap_or_default().to_string();
                let shared = self.shared();
                Arc::new(move || crate::supplies::card(&shared, &id))
            }
            // A client's profile by {reference} (a contact's address or a name): the contact's
            // line (`client-profile`), « Ajouter ▸ Client »'s card (`client-open`); the profiles'
            // file and the store read here, never on the window's thread (review 59 R59-6). Two
            // kinds, as a kind makes only its newest ask: one asker's answer never drops the
            // other's (review 61 R61-2).
            "client-profile" | "client-open" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let reference = asked["reference"].as_str().unwrap_or_default().to_string();
                let shared = self.shared();
                Arc::new(move || crate::invoices::client_profile(&shared, &reference))
            }
            // What a person's side card gathers on their page, by {id}: their papers, agendas,
            // letters, budgets, sites and cards, read here, never on the window's thread (card-unity
            // step 13d).
            "person-page" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let id = asked["id"].as_str().unwrap_or_default().to_string();
                Arc::new(move || crate::persons::page(&id))
            }
            // The cards a person's page offers to link, by {query}: every address book read and the
            // persons' store (made again when old texts name people), never on the window's thread.
            "person-card-choices" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let query = asked["query"].as_str().unwrap_or_default().to_string();
                Arc::new(move || crate::persons::card_choices(&query))
            }
            // Contacts' « Proches » and the person a contact card is: the persons' store and the
            // settings read here, never on the window's thread, once per change (review 62 R62-7:
            // each field written on a person's card read them three times there).
            "household" => {
                let shared = self.shared();
                Arc::new(move || crate::persons::household(&crate::mail::hidden_later(&shared)))
            }
            // The Porch's card of the persons made from older texts (`persons::made_card`): the
            // file and the settings read here, never on the window's thread (review 63 R63-10).
            "persons-made" => Arc::new(crate::persons::made_card),
            "person-of-card" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let uid = asked["uid"].as_str().unwrap_or_default().to_string();
                Arc::new(move || crate::persons::of_card(&uid))
            }
            // A contact card's « How they reach you », by {key}: the settings, the senders' lists
            // and the card read here, never on the window's thread (implementer 66's note).
            "contact-mail" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let key = asked["key"].as_str().unwrap_or_default().to_string();
                Arc::new(move || crate::senders::person_json(&key))
            }
            // Where a contact card's person lives, by {addresses}: the map's places read here, once.
            "contact-place" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let addresses: Vec<String> = asked["addresses"].as_array().map(|all| all.iter().filter_map(|a| a.as_str().map(str::to_string)).collect()).unwrap_or_default();
                // The card's own point, when it has one: its address placed with nothing sent.
                let geo = asked["geo"].as_str().unwrap_or_default().to_string();
                let shared = self.shared();
                Arc::new(move || crate::map::first_placed(&shared, &geo, &addresses))
            }
            // An office's hours on its card, by {key} (OpeningHours.qml): the card, the holidays and
            // the map's state read here, at its open, each change of the contacts and each minute,
            // never on the window's thread (implementer 68's note). "null" for a card gone, so that
            // the `Asked` takes it.
            "contact-hours" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let key = asked["key"].as_str().unwrap_or_default().to_string();
                Arc::new(move || Some(crate::offices::contact_hours(&key)).filter(|t| !t.is_empty()).unwrap_or_else(|| "null".into()))
            }
            // The pages' own lists, read off the window's thread as each page opens (implementer 89's
            // « Left »): the wallet (PapersPage.qml), the letters (LettersPage.qml), each leaving out
            // what waits for its Undo's seconds (in memory); the Porch's cards (PorchPage.qml): the
            // sharing's withheld stores, GitHub's invitation, the topics' first card, the spam card.
            // The Clients page (ClientsPage.qml, `clientsview`): its lists, a client's page by {id}, a
            // row's form by {client, kind, id} or {client, kind, start}, a note by {client, id}, the
            // search over every file by {words}, the templates; every client's file read and opened here.
            "clients-view" => {
                let shared = self.shared();
                Arc::new(move || crate::clientsview::view(&shared))
            }
            // Whom a file a site offered can be filed with (DownloadCard.qml).
            "clients-choices" => {
                let shared = self.shared();
                Arc::new(move || crate::clientsview::choices(&shared))
            }
            "client-file" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let id = asked["id"].as_str().unwrap_or_default().to_string();
                let shared = self.shared();
                Arc::new(move || crate::clientsview::one(&shared, &id))
            }
            "client-row" => {
                let (asked, shared) = (json.clone(), self.shared());
                Arc::new(move || crate::clientsview::row(&shared, &asked))
            }
            // The records written on an appointment (EventCard.qml), by {uri, start}.
            "event-records" => {
                let (asked, shared) = (json.clone(), self.shared());
                Arc::new(move || crate::clientsview::records_on(&shared, &asked))
            }
            "client-note" => {
                let asked = json.clone();
                Arc::new(move || crate::clientsview::note(&asked))
            }
            "clients-search" => {
                let (asked, shared) = (json.clone(), self.shared());
                Arc::new(move || crate::clientsview::found(&shared, &asked))
            }
            "clients-count-form" => Arc::new(crate::clientsview::count_form),
            "clients-count" => {
                let (asked, shared) = (json.clone(), self.shared());
                Arc::new(move || crate::clientsview::counted(&shared, &asked))
            }
            "clients-count-behind" => {
                let (asked, shared) = (json.clone(), self.shared());
                Arc::new(move || crate::clientsview::counted_behind(&shared, &asked))
            }
            "clients-templates" => Arc::new(crate::clientsview::templates),
            "papers-view" => {
                let shared = self.shared();
                Arc::new(move || crate::papers::view(&crate::mail::hidden_later(&shared)))
            }
            "letters-view" => {
                let (qt, shared) = (self.qt_thread(), self.shared());
                Arc::new(move || {
                    // The subjects no record holds come after, from their kept texts.
                    crate::letterrecord::read_subjects(&qt);
                    crate::letters::view_hiding(&crate::mail::hidden_later(&shared))
                })
            }
            // A card's text in {text} ({said} for the spam card's JSON): "" says « no card », which
            // an empty answer could not (Asked.qml takes "" as « not known yet »).
            "share-withheld" => Arc::new(|| crate::backend::json(&crate::share::withheld(false))),
            "github-invite" => Arc::new(|| serde_json::json!({ "text": crate::extensions::github_invite() }).to_string()),
            "topics-card" => Arc::new(|| serde_json::json!({ "text": crate::topics::card() }).to_string()),
            "spam-card" => Arc::new(|| serde_json::json!({ "said": crate::spam::card() }).to_string()),
            // Mail's topics (MailPage.qml: the topic filter and its count), read off the window's thread.
            "topics-view" => Arc::new(crate::topics::view),
            // An event's menu (EventMenu.qml, by {key, start}): what its writers allow, read from its file.
            "event-menu" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let (key, start) = (asked["key"].as_str().unwrap_or_default().to_string(), asked["start"].as_f64().unwrap_or(0.0) as i64);
                let shared = self.shared();
                Arc::new(move || crate::agenda::event_card(&shared, &key, start))
            }
            // The official calendars offered (Agenda ⚙ ▸ Subscribe to a calendar…, SubscribeForm.qml):
            // the configuration read off the window's thread (`subscriptions::officials`).
            "subscribe-officials" => Arc::new(crate::subscriptions::officials),
            // The record of sleep's view (SleepNoted.qml, {period}), read off the window's thread.
            "sleep-noted" => {
                let asked = json.clone();
                Arc::new(move || crate::sleepnoted::view(&asked))
            }
            // A date asked's card, by {kind, key} (`dated::card`), read off the window's thread:
            // an open DatedCard's own reads (`dated-card`), and a link's opening (`dated-open`, a
            // kind of its own so that neither drops the other's answer, review 89 R89-1).
            "dated-card" | "dated-open" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let (dated, key) = (asked["kind"].as_str().unwrap_or_default().to_string(), asked["key"].as_str().unwrap_or_default().to_string());
                let shared = self.shared();
                Arc::new(move || crate::dated::card(&shared, &dated, &key))
            }
            // An open task's card, read whole off the window's thread at each open and each change
            // (TaskPanel.qml `taskAsk`), by {uid}: what `task` gives.
            "task-card" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let uid = asked["uid"].as_str().unwrap_or_default().to_string();
                let shared = self.shared();
                Arc::new(move || work::task(&shared, &uid))
            }
            "event-card" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let key = asked["key"].as_str().unwrap_or_default().to_string();
                let start = asked["start"].as_f64().unwrap_or(0.0) as i64;
                let moved = asked["moved"].as_bool().unwrap_or(false);
                let shared = self.shared();
                Arc::new(move || crate::agenda::event_card_whole(&shared, &key, start, moved))
            }
            // What a folder of notes holds, by {path, n} (`n` makes each question its own), before it goes.
            "note-folder-holds" => {
                let asked: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                let path = asked["path"].as_str().unwrap_or_default().to_string();
                Arc::new(move || work::note_folder_holds(&path))
            }
            // The Agenda's « Liste », by {words, from, to, guests, every_agenda} and the view's
            // kept display (`thingsearch::agenda_list`): every event read, never on the window's thread.
            "agenda-list" => {
                let (shared, asked) = (self.shared(), json.clone());
                Arc::new(move || crate::thingsearch::agenda_list(&shared, &asked))
            }
            _ => return QString::default(),
        };
        if said {
            QString::from(&crate::asked::ask_said(&self.qt_thread(), &kind, &json, work))
        } else {
            QString::from(&crate::asked::ask(&self.qt_thread(), &kind, &json, work))
        }
    }

    fn store_window_reads(&self) -> QString {
        let reads = sioul_core::sealed::window_reads();
        let sealed = sioul_core::sealed::opened().is_ok();
        QString::from(&serde_json::json!({ "sealed": sealed, "opened": reads.opened, "kept": reads.kept, "looked": reads.looked, "written": reads.written, "stat": reads.stat, "keyring": reads.keyring }).to_string())
    }

    fn grab_steps(&self) -> QString {
        let steps = std::env::var("SIOUL_GRAB_STEPS").unwrap_or_else(|_| "pages".into());
        // "tablet": the pages at a tablet's 1280 by 800, its kind a tablet (tools/demo/run.sh sets
        // SIOUL_DEVICE_KIND), Android's lack of a title bar and its touch stood in for (main.qml's
        // `tabletGrab`): pictures alone, to see that a tablet gets a computer's layout.
        if steps == "tablet" {
            return QString::from(&steps);
        }
        // "tour" and its parts ("tour-pages" each place and its tabs, "tour-panels" each place's ⚙,
        // "tour-settings" each section of Settings with its folds and Details open, "tour-reach" What
        // reaches you's tabs and one of each of its editors, "tour-accounts" each account and the first
        // step of adding each kind, "tour-cards" one card of each type of thing, "tour-health" Health):
        // pictures alone of the whole window, for a review of it (main.qml's `tourPlan`). They open,
        // look and close, never save, send, delete nor change a setting, and name nothing of the demo's:
        // allowed in every build, on any profile (docs/building.md, "The tour").
        if TOUR_LISTS.contains(&steps.as_str()) {
            return QString::from(&steps);
        }
        // The other steps archive, delete and send mail, answer invitations:
        // against test servers, from the test build only. "demo", "phone" and
        // "drag" take pictures alone; "taskform" makes tasks and rates them, "review"
        // closes the day with its review (docs/reviews.md), "site-open", "site-quit" and
        // "site-during" open the test site, close its pages and the window
        // (tools/check-sites.py quit), "site-share" shares its screen (tools/check-sites.py share),
        // "site-devices" changes the devices of its calls (tools/check-sites.py devices),
        // colour: "site-colour" takes its pictures in the screen's colours (tools/check-colour.py),
        // "rail" shows the places with their icons alone and with their
        // names (main.qml), "pauses" free time and the pause (docs/pauses.md), "blocks" a task pinned to a
        // time and left to the plan again (docs/tasks.md), "unsubscribe" a newsletter open
        // with its Unsubscribe button (docs/client.md), "attention" what reaches you, by time,
        // by person, Sioul's own, its exceptions and do not disturb, and a person's sheet
        // (docs/attention.md), "line" the status line with all it
        // may hold, a new draft deleted and taken back (docs/design.md), "share-panel" the
        // sharing's tab before sharing, its two ways (docs/database.md), "join" the Porch's card
        // and the sign-in's panel at each step, stood in for, and a sharing device's "Add a
        // device", "Forget it now" and a phone's question whether it replaces another
        // (docs/database.md), "share-send" sharing
        // started in the profile, the build, the send's switch and "Send everything again",
        // then "Stop sharing" asking first, cancelled (docs/database.md), "spam" the spam
        // filter's settings and the words it puts beside mail (docs/spam-filter.md), "mail-search" the
        // search by conditions, its results, a selection held over a folder (docs/client.md), "mail-filters"
        // the mail filters in Mail's ⚙, their editor, a run's preview, a search made a filter, "security-key"
        // the setup of the demo's software security key and a message signed at Send with it (docs/client.md),
        // "calls" the calls a phone declined on a computer's Porch and a person's calls of the month (docs/porch.md),
        // "words" Settings ▸ Words, a line's lists changed and taken back (docs/words.md),
        // "rules" the Rules page, its editor at each step, a rule from a message, its presets (docs/rules.md),
        // "health-gpg" a prescription's medicines and their takes as rows, and the security key's
        // GnuPG steps as buttons with their commands to copy (docs/health.md, docs/client.md),
        // "movetask" one of the demo's tasks moved to its other list (docs/tasks.md), "steps" a
        // task's steps moved in their order, its step menu and its form (docs/tasks.md), "checklist" a
        // task's and an event's lists ticked (docs/tasks.md), "composed" a task made a step and its
        // own again, a step folded, a bigger task done with its last step (docs/tasks.md), "pair" the
        // doctor's appointment given a task to prepare it, untied and tied again (docs/tasks.md), "ties" a task
        // tied to one time of a repeating event, found by its field's rows (docs/tasks.md), "compose"
        // the writing window, an answer and a new message, its drafts made and deleted (docs/building.md),
        // "texts" the Texts page, its conversations and a text's states (docs/texts.md),
        // "ai" Settings ▸ AI agents (what is in no project, texts, the spam filter), a project opened to agents on its page, an agent's text
        // draft in the Texts page used, nothing sent (docs/mcp.md),
        // "health" the Health page, its week, its settings (⚙), a block's menu and its change
        // for one day, closed unsaved (docs/health.md), "tiles" the costs as tiles in a task's
        // form, an event's and "How was it?", at three widths (docs/capacity.md), "attachments"
        // a message's attachments unfolded, a phone's words with "phone", nothing opened (docs/client.md),
        // "projects-file" the projects' file under its first name renamed from Settings
        // (make-demo.py --old-projects, docs/notes-folder.md), "memory" every page as "pages" opens
        // them, then the profile's sites, held at each moment measured (tools/measure-memory.py),
        // "bitwarden-wait" the unlock dialog waiting for Bitwarden, then its answer (no account
        // set: no server asked), "tray" the window hidden as to the tray and brought back,
        // "notes-shared" a note changed on another device while shown, read then typed in
        // (docs/database.md, "Notes"), "reach" the status line's button of what reaches you and
        // its card, each state pressed and back to As usual (docs/do-not-disturb.md), "agenda" the
        // agenda's Day and Week, its Show menu, its filter's list, Agenda ⚙'s agendas and conflicts,
        // a phone's Week list and landscape (pictures alone), "cards" every
        // object's card opened from the agenda and Tasks, then Back (pictures alone), "taskviews" Now, the List
        // folded and a task opened, the Board, the Gantt and a composed task's details, on a phone the List
        // and Now sideways too (pictures alone), "mail-open" a
        // message opened as a tie, then one not on this device (docs/client.md), "safe-area" the event form
        // with Android's system bars stood in for, below then beside (pictures alone), "mailbox" every
        // address's mail, a selection across two, the Spam chip (pictures alone), "mailbox-measure" the
        // mailbox and a folder timed and counted (make-demo.py's --bulk), "porch-notices" the Porch's
        // sections and rows, a section's help, a row dismissed and its Undo (pictures alone), "budgets-page" the
        // budgets page, What is coming with its month, the bank accounts (pictures alone), "money-tabs" the
        // Budgets page's four tabs, a movement's menu and pane, New movement, the declaration (pictures alone), "letters-page" the Letters page and its settings (pictures alone), "persons" the household on
        // Contacts, a child's page, the Papers page's chips and a paper's "For" (pictures alone; docs/persons.md), "crud" your
        // availability shared by a link and an agenda's link in Agenda ⚙, then the Day (docs/client.md), "availability"
        // "chain" the chain of ties from a project, drawn and as an outline, "+" pressed, a card
        // beside it and Back (pictures alone; docs/tasks.md),
        // Agenda ⚙ ▸ Your availability and its "Share with…" (pictures alone; docs/client.md), "topics" day one's
        // card, the mailbox with its rows' topics, one topic's mail, "Topic…" and Mail ▸ ⚙ ▸ Topics (pictures alone; docs/topics.md),
        // Day's times shown over a block, its handles, the "+" of an empty quarter, a meal's menu with "Had it", the
        // Week's named meals and nights (pictures alone; docs/client.md), "eventcard" an appointment's card with its
        // status, its place's buttons and its map, a tentative one, the event form's place suggested (pictures
        // alone; docs/client.md), "invite" a meeting you organize, its form's guests and what Save says first
        // (pictures alone, nothing saved; docs/client.md), "contact-address" a contact's card with its postal
        // address and Directions (a picture alone), "contact-card" a contact's card with two address
        // books and a new card's form asking its book (pictures alone), "hours" an office's card with its opening hours,
        // their form, a lookup asked and its list (the demo's examples), the panel of a call that
        // follows the card (pictures alone; docs/tasks.md), "rest" the window left alone, shown, hidden, then with
        // its sites kept behind the Porch, "rest-shared" the same with sharing started first
        // (tools/measure-idle.py), "idle" the Porch alone, a minute of it counted (tests/idle.rs), "release"
        // six pages shown with the pages' keeper's delay made short, then those let go checked (tests/page_release.rs), "invoices" Money ▸ Invoices: a project's client profile,
        // its Make the invoice in the editor, issued, its pane, Paid…, the list, Settings ▸
        // Invoices (the guide's pictures; docs/projects.md), "views" the Week's steps by area and the
        // Time page by area (pictures alone; docs/areas.md), "shell" Settings' tabs and, on a phone, its
        // list of sections, Tasks ▸ List, the Agenda's Week, Money, Accounts and a movement's form
        // (pictures alone; docs/qt-quick.md), "downloads" a file a site offers asked in its card over
        // the site, kept in Downloads, then a program's card cancelled (a local page, no site reached;
        // docs/sites.md), "household" Your people in What reaches you, their sheet and page, and a
        // phone's calls with their row (pictures alone; docs/attention.md), "notes-find" Notes found by
        // their text, a note's outline, the dated lists and one type (pictures alone; docs/tasks.md),
        // "extension-log" an extension's card with its last
        // problem's detail and its Details… (make-demo.py --extension; pictures alone; docs/extensions.md),
        // "bookmarks" the Bookmarks page and its add form (pictures alone; docs/bookmarks.md),
        // "clipboard" Ctrl+X and Ctrl+V pressed by build.yml's script in fields of the window, a modal card and a popover, what each did said in the log (docs/qt-quick.md),
        // "extension-tasks" Settings ▸ Extensions with the GitHub extension's sets of tasks and a task it brought (make-demo.py --github; pictures alone; docs/extensions.md), on a demo profile only.
        // "reader-files" the messages listed in reader-files.txt opened in the reader (pictures alone; docs/building.md).
        if cfg!(feature = "insecure-test-tls") || steps == "demo" || steps == "phone" || steps == "drag" || (["clipboard", "extension-tasks", "porch-notices", "taskform", "review", "site-open", "site-quit", "site-during", "site-share", "site-devices", "site-colour", "rail", "pauses", "blocks", "unsubscribe", "leave-spam", "attention", "line", "share-panel", "join", "share-send", "spam", "mail-search", "mail-filters", "rules", "security-key", "health-gpg", "calls", "words", "movetask", "compose", "texts", "ai", "health", "tiles", "attachments", "projects-file", "memory", "bitwarden-wait", "tray", "notes-shared", "microsoft", "reach", "steps", "checklist", "composed", "pair", "agenda", "cards", "taskviews", "mail-open", "safe-area", "mailbox", "mailbox-measure", "speed", "window-reads", "budgets-page", "money-tabs", "chain", "letters-page", "persons", "clients", "crud", "availability", "topics", "timeline", "eventcard", "invite", "contact-address", "contact-card", "hours", "ties", "rest", "rest-shared", "idle", "release", "invoices", "shell", "views", "address-books", "phones", "calendars", "storage", "downloads", "household", "notes-find", "extension-log", "bookmarks", "reader-files"].contains(&steps.as_str()) && offline()) {
            return QString::from(&steps);
        }
        QString::from("pages")
    }
}

// Sharing, part by part, and the versions kept before other devices' changes (`share`).
impl qobject::Sioul {
    fn set_notes_carried(self: Pin<&mut Self>, carried: bool) -> QString {
        QString::from(&crate::share::set_notes_carried(&self.shared().hours, carried))
    }

    fn moved_file(&self, url: &QString) -> QString {
        let url = url.to_string();
        if !url.starts_with("file:") {
            return QString::default();
        }
        QString::from(&sioul_core::storage::moved_to(&sioul_core::config::state_dir(), &local_path(&url)).map(|to| file_url(&to)).unwrap_or_default())
    }

    fn folder_carrier(&self, folder: &QString) -> QString {
        let folder = local_path(folder.to_string().trim());
        QString::from(&crate::share::carrier_of(&folder).map(|carrier| say("storage-move-carried", &[("carrier", carrier)])).unwrap_or_default())
    }

    fn openable_url(&self, target: &QString) -> QString {
        let text = target.to_string();
        let path = if text.starts_with("file:") { local_path(&text) } else { std::path::PathBuf::from(&text) };
        match crate::storegate::openable(&path) {
            Some(copy) => QString::from(&file_url(&copy)),
            None if text.starts_with("file:") => QString::from(&text),
            None => QString::from(&file_url(&path)),
        }
    }

    fn store_page(&self) -> QString {
        QString::from(&crate::storesettings::page_json(&self.shared().store_sealing))
    }

    fn seal_prepare(&self) -> bool {
        crate::storesettings::prepare(&self.shared().store_sealing)
    }

    fn seal_code(&self) -> QString {
        QString::from(&crate::storesettings::prepared_code(&self.shared().store_sealing))
    }

    fn seal_confirm_code(&self) -> bool {
        crate::storesettings::confirm_code(&self.shared().store_sealing)
    }

    fn seal_passphrase(&self, passphrase: &QString, sharing: bool) -> QString {
        QString::from(&crate::storesettings::prepared_passphrase(&self.shared().store_sealing, &passphrase.to_string(), sharing))
    }

    fn seal_now(&self) -> bool {
        let qt = self.qt_thread();
        crate::storesettings::seal_now(&self.shared().store_sealing, move || features_now(&qt))
    }

    fn seal_drop(&self) {
        crate::storesettings::drop_prepared(&self.shared().store_sealing);
    }

    fn start_again_here(&self) -> bool {
        crate::phonestore::start_again()
    }

    fn open_again_here(&self, way: &QString, typed: &QString) -> bool {
        crate::phonestore::open_again(way.to_string() == "passphrase", typed.to_string())
    }

    fn unseal_store_here(&self) -> bool {
        crate::phonestore::unseal()
    }

    fn seal_stop(&self) {
        crate::phonestore::stop_now();
    }

    fn seal_go_on(&self) -> bool {
        crate::phonestore::go_on()
    }

    fn change_store_passphrase(&self, current: &QString, passphrase: &QString, sharing: bool) -> bool {
        crate::storesettings::change_passphrase(current.to_string(), passphrase.to_string(), sharing)
    }

    fn remove_store_way(&self, kind: &QString, card: &QString, current: &QString, accept_loss: bool) -> bool {
        crate::storesettings::remove_way(kind.to_string(), card.to_string(), current.to_string(), accept_loss)
    }

    fn new_recovery_code(&self) -> QString {
        QString::from(&crate::storesettings::new_code(&self.shared().store_new_code))
    }

    fn keep_new_recovery_code(&self) -> bool {
        crate::storesettings::keep_code(&self.shared().store_new_code)
    }

    fn drop_new_recovery_code(&self) {
        crate::storesettings::drop_code(&self.shared().store_new_code);
    }

    fn add_card_ways(&self) {
        crate::storesettings::add_cards();
    }

    fn copy_secret(&self, text: &QString) -> bool {
        crate::steps::java("secret-copy", &serde_json::json!({ "text": text.to_string() }).to_string())["copied"] == true
    }

    fn secret_shown(&self, on: bool) {
        let _ = crate::steps::java("secret-shown", &serde_json::json!({ "on": on }).to_string());
    }

    fn code_group_is(&self, code: &QString, group: i32, typed: &QString) -> bool {
        crate::storegate::code_group_is(&code.to_string(), group, &typed.to_string())
    }

    fn export_store_copy(&self, url: &QString, clients: bool) -> bool {
        crate::storesettings::export(&url.to_string(), clients)
    }

    fn check_store(&self, repair: bool) -> bool {
        crate::storesettings::check(repair)
    }

    fn set_versions_kept(&self, n: i32) {
        if let Ok(store) = sioul_core::sealed::opened()
            && let Err(e) = store.set_versions(usize::try_from(n).unwrap_or(0))
        {
            eprintln!("Sioul: the earlier versions kept could not be set: {e}");
        }
    }

    fn folder_sealed(&self, folder: &QString) -> QString {
        let text = folder.to_string();
        let text = text.trim();
        if text.is_empty() {
            return QString::default();
        }
        let folder = sioul_core::config::expand_home(&local_path(text).to_string_lossy());
        QString::from(&if sioul_core::sealed::files::would_seal(&folder) { say("storage-sealed-tradeoff", &[]) } else { String::new() })
    }

    fn take_out_old_files(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            let line = crate::storage::take_out();
            let qt_again = qt.clone();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().set_status(QString::from(&line)));
            storage_move_now(&hours_kept, &qt_again);
        });
    }

    fn move_lists(self: Pin<&mut Self>, papers: &QString, letters: &QString, carry: bool) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (papers, letters) = (papers.to_string(), letters.to_string());
        crate::storage::begin();
        storage_move_now(&self.shared().hours, &qt);
        let hours_kept = self.shared().hours.clone();
        crate::spawn_named("backend", move || {
            let line = crate::storage::move_now(&hours_kept, &papers, &letters, carry).unwrap_or_else(|problem| problem);
            let qt_again = qt.clone();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().set_status(QString::from(&line)));
            storage_move_now(&hours_kept, &qt_again);
            // What reads Sioul's lists, papers and letters is shown again from where they are now.
            show(&qt_again, &shared);
            work::show_work(&qt_again, &shared);
            crate::share::exchange(&qt_again, &shared);
        });
    }

    fn set_share_part(self: Pin<&mut Self>, part: &QString, on: bool) -> QString {
        let problem = crate::share::set_part(&self.shared().hours, &part.to_string(), on);
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn share_history(self: Pin<&mut Self>, filter: &QString) {
        let (qt, filter) = (self.qt_thread(), filter.to_string());
        crate::spawn_named("backend", move || {
            let listed = crate::share::history(&filter);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().share_listed(QString::from(&listed)));
        });
    }

    fn share_put_back_preview(&self, part: &QString, file: &QString, stamp: &QString) -> QString {
        QString::from(&crate::share::put_back_preview(&part.to_string(), &file.to_string(), &stamp.to_string()))
    }

    fn share_put_back(self: Pin<&mut Self>, part: &QString, file: &QString, stamp: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (part, file, stamp) = (part.to_string(), file.to_string(), stamp.to_string());
        // Off the window's thread: it waits for an exchange running, and copies a file whole.
        crate::spawn_named("backend", move || {
            // Your calendar's item or contact set aside, or a local calendar's file: through the
            // agenda's one rule, then sent by its account's sync (the check of ef8c0ca, item 3).
            let (problem, said) = if part == sioul_sync::history::ACCOUNTS || crate::share::vdir_item(&file) {
                match crate::share::put_back_item(&part, &file, &stamp) {
                    Ok((account, said)) => {
                        if !account.is_empty() {
                            crate::pim::nudge(&shared, &account);
                        }
                        (String::new(), said)
                    }
                    Err(e) => (e, String::new()),
                }
            } else {
                let problem = crate::share::put_back(&part, &file, &stamp);
                let said = if problem.is_empty() { crate::share::put_back_said(&file, &stamp) } else { String::new() };
                (problem, said)
            };
            let store = crate::share::store_of(&file);
            if !said.is_empty() {
                // Put back as if it came: each kind it holds said to its views (changes.rs).
                crate::changes::arrived_stores(&qt, &shared, &std::iter::once(store.clone()).collect());
            }
            let done = problem.clone();
            let _ = qt.queue(move |mut sioul| {
                if !said.is_empty() {
                    sioul.as_mut().set_status(QString::from(&said));
                    // The pages showing it read it again.
                    sioul.as_mut().shared_in(QString::from(&store));
                }
                sioul.as_mut().share_put_back_done(QString::from(&done));
            });
            if problem.is_empty() {
                crate::work::show_work(&qt, &shared);
                crate::share::exchange(&qt, &shared);
            }
        });
    }

    fn share_confirm_gone(self: Pin<&mut Self>, store: &QString) -> QString {
        let problem = crate::share::confirm_gone(&store.to_string());
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn share_take_out_medicines(self: Pin<&mut Self>, file: &QString) -> QString {
        let problem = crate::share::take_out_medicines(&self.shared().hours, &file.to_string());
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn share_withheld(&self) -> QString {
        QString::from(&json(&crate::share::withheld(false)))
    }

    fn share_set_aside_days(self: Pin<&mut Self>) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        // On a thread of its own: it waits a few seconds at most for the exchange running (`share::SET_ASIDE_WAIT`).
        crate::spawn_named("backend", move || {
            let said = match crate::share::set_aside_days(&sioul_core::needs::Days::default_path()) {
                Ok(_) => tr().text("share-days-taken-back", None),
                Err(e) => e,
            };
            crate::health::day_written(&shared.hours);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().share_days_taken_back(QString::from(&said)));
            crate::share::exchange(&qt, &shared);
        });
    }

    fn share_put_back_withheld(self: Pin<&mut Self>, store: &QString) {
        let (qt, shared, store) = (self.qt_thread(), self.shared(), store.to_string());
        crate::spawn_named("backend", move || {
            let problem = crate::share::put_back_withheld(&store);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().share_withheld_back(QString::from(&problem)));
            // Found back by the next exchange, as any file written here: nothing leaves.
            crate::work::show_work(&qt, &shared);
            crate::share::exchange(&qt, &shared);
        });
    }

    fn share_act(self: Pin<&mut Self>, token: &QString, act: &QString, json: &QString) {
        let (qt, shared) = (self.qt_thread(), self.shared());
        let (token, act, args) = (token.to_string(), act.to_string(), json.to_string());
        let queue = shared.share_acts.clone();
        queue.put(
            "share-acts",
            Box::new(move || {
                let problem = share_act_made(&qt, &shared, &act, &serde_json::from_str(&args).unwrap_or_default());
                let _ = qt.queue(move |mut sioul| {
                    sioul.as_mut().share_acted(QString::from(&token), QString::from(&problem));
                    // Said in the status line, always in sight (R97-3, review 100 R100-1), but when
                    // a host said it right under the control that asked, heard during the signal
                    // (`share_heard`: the Porch's withheld card on screen, R97-13).
                    if !answer_heard(&shared, &token) && !problem.is_empty() {
                        sioul.as_mut().set_status_background(QString::default());
                        sioul.as_mut().set_status(QString::from(&problem));
                    }
                });
            }),
        );
    }

    fn share_heard(&self, token: &QString) {
        self.shared().share_heard.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(token.to_string());
    }

    fn share_take_out_withheld(self: Pin<&mut Self>, store: &QString) -> QString {
        let problem = crate::share::take_out_withheld(&store.to_string());
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn device_files(&self, id: &QString) -> QString {
        QString::from(&crate::share::device_files(&id.to_string()))
    }

    fn device_remove_files(self: Pin<&mut Self>, id: &QString) -> QString {
        let problem = crate::share::remove_device_files(&id.to_string());
        // The doses read what counts now; the server's copies go at the next sending.
        crate::health::show_health(&self.qt_thread(), &self.shared());
        crate::share::exchange(&self.qt_thread(), &self.shared());
        QString::from(&problem)
    }

    fn texts_attach(self: Pin<&mut Self>, json: &QString) {
        let (qt, json) = (self.qt_thread(), json.to_string());
        crate::spawn_named("backend", move || {
            let attached = crate::texts::attach(&json);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().texts_attached(QString::from(&attached)));
        });
    }

    fn share_estimate(self: Pin<&mut Self>, part: &QString) {
        let (qt, part) = (self.qt_thread(), part.to_string());
        crate::spawn_named("backend", move || {
            let counted = crate::share::estimate(&part);
            let _ = qt.queue(move |mut sioul| sioul.as_mut().share_estimated(QString::from(&counted)));
        });
    }

    fn spam_status(&self) -> QString {
        QString::from(&crate::spam::status())
    }

    fn spam_train(self: Pin<&mut Self>, named: &QString) -> QString {
        let named: Vec<String> = serde_json::from_str(&named.to_string()).unwrap_or_default();
        QString::from(&crate::spam::train(self.qt_thread(), self.shared(), named))
    }

    fn spam_stop(self: Pin<&mut Self>) {
        crate::spam::stop(self.qt_thread());
    }

    fn spam_card(&self) -> QString {
        QString::from(&crate::spam::card())
    }

    fn spam_card_away(mut self: Pin<&mut Self>, again: bool) -> QString {
        let said = crate::spam::card_away(&self.shared().hours, again);
        let status = crate::spam::status();
        self.as_mut().spam_changed(QString::from(&status));
        QString::from(&said)
    }

    fn topics(&self) -> QString {
        QString::from(&crate::topics::view())
    }

    fn tag_messages(self: Pin<&mut Self>, keys: &QString, topic: &QString) {
        crate::topics::tag(&self.qt_thread(), &self.shared(), &mail::rows_of(&keys.to_string()), &topic.to_string());
    }

    fn new_topic(self: Pin<&mut Self>, keys: &QString, name: &QString) -> QString {
        QString::from(&crate::topics::new_topic(&self.qt_thread(), &self.shared(), &mail::rows_of(&keys.to_string()), &name.to_string()))
    }

    fn sender_topic(self: Pin<&mut Self>, key: &QString, topic: &QString, rule: &QString) {
        crate::topics::sender_rule(&self.qt_thread(), &self.shared(), &key.to_string(), &topic.to_string(), &rule.to_string());
    }

    fn forget_sender_topic(self: Pin<&mut Self>, address: &QString, topic: &QString) {
        if let Some(found) = load_config().topics.iter().find(|t| t.id == topic.to_string()).cloned() {
            crate::topics::set_rule(&self.qt_thread(), &self.shared(), &address.to_string(), &found, sioul_core::topics::labels::Rule::Off);
        }
    }

    fn rename_topic(self: Pin<&mut Self>, topic: &QString, name: &QString) -> QString {
        QString::from(&crate::topics::rename(&self.qt_thread(), &self.shared(), &topic.to_string(), &name.to_string()))
    }

    fn remove_topic(self: Pin<&mut Self>, topic: &QString) {
        crate::topics::remove(&self.qt_thread(), &self.shared(), &topic.to_string());
    }

    fn find_topic_groups(self: Pin<&mut Self>) {
        crate::topics::find_groups(&self.qt_thread());
    }

    fn name_topic_group(self: Pin<&mut Self>, index: i32, name: &QString) -> QString {
        QString::from(&crate::topics::name_group(&self.qt_thread(), &self.shared(), usize::try_from(index).unwrap_or(usize::MAX), &name.to_string()))
    }

    fn name_topic_sender(self: Pin<&mut Self>, index: i32, name: &QString) -> QString {
        QString::from(&crate::topics::name_sender(&self.qt_thread(), &self.shared(), usize::try_from(index).unwrap_or(usize::MAX), &name.to_string()))
    }

    fn topic_presets(&self) -> QString {
        QString::from(&crate::topics::presets_offered())
    }

    fn start_topic_preset(self: Pin<&mut Self>, id: &QString) -> QString {
        QString::from(&crate::topics::start_preset(&self.qt_thread(), &self.shared(), &id.to_string()))
    }

    fn topics_card(&self) -> QString {
        QString::from(&crate::topics::card())
    }

    fn github_invite(&self) -> QString {
        QString::from(&crate::extensions::github_invite())
    }

    fn mail_filters(&self) -> QString {
        QString::from(&crate::filters::view())
    }

    fn set_mail_filters(self: Pin<&mut Self>, filters: &QString, shown: &QString) -> QString {
        QString::from(&crate::filters::save(&filters.to_string(), &shown.to_string()))
    }

    fn mail_filter_said(&self, filter: &QString) -> QString {
        QString::from(&crate::filters::said(&filter.to_string()))
    }

    fn mail_filter_try(self: Pin<&mut Self>, filter: &QString) {
        crate::filters::try_one(self.qt_thread(), filter.to_string());
    }

    fn mail_filters_preview(self: Pin<&mut Self>) {
        crate::filters::preview(self.qt_thread());
    }

    fn mail_filters_run(self: Pin<&mut Self>) -> QString {
        QString::from(&crate::filters::run(&self.qt_thread(), &self.shared()))
    }

    fn leave_spam_look(self: Pin<&mut Self>) {
        crate::leave::look(&self.qt_thread(), &self.shared(), false);
    }

    fn leave_spam_run(self: Pin<&mut Self>, keys: &QString) {
        crate::leave::run(&self.qt_thread(), &self.shared(), &keys.to_string());
    }

    fn new_mail_filter(self: Pin<&mut Self>, given: &QString) -> QString {
        QString::from(&crate::filters::new_from(&given.to_string()))
    }

    fn rule_from_search(&self, given: &QString) -> QString {
        QString::from(&crate::filters::rule_from_search(&given.to_string()))
    }

    fn rules_catalogue(&self) -> QString {
        QString::from(&crate::wiring::catalogue())
    }

    fn rules_choices(&self) -> QString {
        QString::from(&crate::wiring::choices(&self.shared()))
    }

    fn rule_sentence(&self, rule: &QString) -> QString {
        QString::from(&crate::wiring::said(&self.shared(), &rule.to_string()))
    }

    fn rule_preview(self: Pin<&mut Self>, rule: &QString) {
        crate::wiring::preview(self.qt_thread(), rule.to_string());
    }

    fn take_private_rule_previews(self: Pin<&mut Self>) {
        crate::wiring::take_private_previews(self.qt_thread());
    }

    fn save_rule(self: Pin<&mut Self>, rule: &QString, also: bool) -> QString {
        QString::from(&crate::wiring::save(&self.qt_thread(), &self.shared(), &rule.to_string(), also))
    }

    fn set_rule_on(self: Pin<&mut Self>, id: &QString, on: bool) {
        crate::wiring::switch_rule(&self.qt_thread(), &self.shared(), id.to_string(), on);
    }

    fn remove_rule(self: Pin<&mut Self>, id: &QString) {
        crate::wiring::remove(&self.qt_thread(), &self.shared(), &id.to_string());
    }

    fn remove_rules(self: Pin<&mut Self>, ids: &QString) {
        let ids: Vec<String> = serde_json::from_str(&ids.to_string()).unwrap_or_default();
        crate::wiring::remove_many(&self.qt_thread(), &self.shared(), &ids);
    }

    fn duplicate_rules(self: Pin<&mut Self>, ids: &QString) {
        let ids: Vec<String> = serde_json::from_str(&ids.to_string()).unwrap_or_default();
        crate::wiring::duplicate_many(&self.qt_thread(), &self.shared(), &ids);
    }

    fn set_rules_on(self: Pin<&mut Self>, rules: &QString, presets: &QString, on: bool) {
        let rules: Vec<String> = serde_json::from_str(&rules.to_string()).unwrap_or_default();
        let presets: Vec<String> = serde_json::from_str(&presets.to_string()).unwrap_or_default();
        crate::wiring::switch_many(&self.qt_thread(), &self.shared(), rules, presets, on);
    }

    fn rules_migrate_plan(&self) -> QString {
        QString::from(&crate::wiring::migrate_plan())
    }

    fn project_mail(&self, project: &QString) -> QString {
        QString::from(&crate::wiring::project_mail(&self.shared(), &project.to_string()))
    }

    fn set_project_mail(self: Pin<&mut Self>, project: &QString, id: &QString, lists: &QString) -> QString {
        QString::from(&crate::wiring::set_project_mail(&self.qt_thread(), &self.shared(), &project.to_string(), &id.to_string(), &lists.to_string()))
    }

    fn budget_mail(&self, budget: &QString) -> QString {
        QString::from(&crate::wiring::budget_mail(&self.shared(), &budget.to_string()))
    }

    fn set_budget_mail(self: Pin<&mut Self>, budget: &QString, id: &QString, lists: &QString, way: &QString) -> QString {
        QString::from(&crate::wiring::set_budget_mail(&self.qt_thread(), &self.shared(), &budget.to_string(), &id.to_string(), &lists.to_string(), &way.to_string()))
    }

    fn fold_budget_mail(self: Pin<&mut Self>, budget: &QString) -> QString {
        QString::from(&crate::wiring::fold_budget_mail(&self.qt_thread(), &self.shared(), &budget.to_string()))
    }

    fn rules_migrate(self: Pin<&mut Self>) {
        crate::wiring::migrate(&self.qt_thread(), &self.shared());
    }

    fn undo_rule_act(self: Pin<&mut Self>, act: &QString) {
        crate::wiring::undo_act(&self.qt_thread(), &self.shared(), &act.to_string());
    }

    fn rule_not_for_this_one(self: Pin<&mut Self>, rule: &QString, object: &QString) {
        crate::wiring::not_for_this_one(&self.qt_thread(), &self.shared(), &rule.to_string(), &object.to_string());
    }

    fn rule_from_message(&self, key: &QString) -> QString {
        QString::from(&crate::wiring::from_message(&key.to_string()))
    }

    fn rule_from_preset(&self, id: &QString) -> QString {
        QString::from(&crate::wiring::from_preset(&id.to_string()))
    }

    fn set_preset_on(self: Pin<&mut Self>, id: &QString, on: bool) {
        crate::wiring::switch_preset(&self.qt_thread(), &self.shared(), id.to_string(), on);
    }

    fn set_preset_choice(self: Pin<&mut Self>, id: &QString, choice: &QString, on: bool) {
        crate::wiring::set_preset_choice(&self.qt_thread(), &self.shared(), &id.to_string(), &choice.to_string(), on);
    }

    fn call_card(&self, address: &QString) -> QString {
        QString::from(&crate::calls::card(&address.to_string()))
    }

    fn text_card(&self, address: &QString) -> QString {
        QString::from(&crate::texts::card(&address.to_string()).to_string())
    }

    fn text_ties(&self, addresses: &QString) -> QString {
        QString::from(&work::text_ties(&self.shared(), &addresses.to_string()))
    }

    fn rules_starts_ask(self: Pin<&mut Self>) {
        crate::wiring::starts(&self.qt_thread(), &self.shared());
    }

    fn rule_offered(&self, key: &QString) -> bool {
        crate::wiring::offered(&key.to_string())
    }

    fn helper_known(&self) -> bool {
        crate::handover::known(&self.shared())
    }

    fn save_rule_model(self: Pin<&mut Self>, token: &QString, model: &QString) {
        // Written by the settings' writer, in order with every setting asked, never on the
        // window's thread (the owner's rule of 15 December 2026); answered by `rule_model_saved`.
        let (qt, shared) = (self.qt_thread(), self.shared());
        let order = crate::settingswriter::Order { key: RULE_MODEL_SAVE.to_string(), shown: None, value: config::SettingValue::Text(model.to_string()), raw: token.to_string(), access: false };
        shared.settings_writer.ask(order, setting_work(&qt, &shared));
    }

    fn set_share_backup(self: Pin<&mut Self>, on: bool) -> QString {
        let problem = crate::share::set_backup(on);
        // Looked for and fetched with the exchange, off the window's thread.
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn set_share_send(self: Pin<&mut Self>, on: bool) -> QString {
        let problem = crate::share::set_send(on);
        // Switched on: what changed here goes with the next exchange, now.
        if problem.is_empty() && on {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }
    fn share_send_again(self: Pin<&mut Self>) {
        crate::share::send_again(&self.qt_thread(), &self.shared());
    }
    fn share_backup_place(self: Pin<&mut Self>, place: &QString) -> QString {
        let problem = crate::share::set_backup_place(&place.to_string());
        if problem.is_empty() {
            crate::share::exchange(&self.qt_thread(), &self.shared());
        }
        QString::from(&problem)
    }

    fn start_sharing_on_server(self: Pin<&mut Self>, account: &QString, place: &QString, passphrase: &QString, again: &QString) {
        crate::share::start_on_server(&self.qt_thread(), &self.shared(), account.to_string(), place.to_string(), passphrase.to_string(), again.to_string());
    }

    fn join_sign_in(self: Pin<&mut Self>, server: &QString) {
        crate::join::sign_in(&self.qt_thread(), server.to_string());
    }

    fn join_open_again(self: Pin<&mut Self>) {
        crate::join::open_again(&self.qt_thread());
    }

    fn join_look_again(self: Pin<&mut Self>) {
        crate::join::look_again(&self.qt_thread());
    }

    fn join_cancel(self: Pin<&mut Self>) {
        crate::join::cancel(&self.qt_thread());
    }

    fn join_status(&self) -> QString {
        QString::from(&crate::join::status())
    }

    fn join_folder(self: Pin<&mut Self>, place: &QString, passphrase: &QString, again: &QString) {
        crate::join::join(&self.qt_thread(), &self.shared(), place.to_string(), passphrase.to_string(), again.to_string());
    }

    fn join_done(self: Pin<&mut Self>) {
        crate::join::done(&self.qt_thread());
    }

    fn join_replace(self: Pin<&mut Self>, device: &QString, yes: bool) -> QString {
        QString::from(&crate::join::replace(&self.qt_thread(), &self.shared(), &device.to_string(), yes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the status line says after a mail folder was deleted with what it
    /// held (review-1 M3, M4): done, its messages counted or none; on Gmail the
    /// label alone; stopped, why first, then what is already done (messages in
    /// the trash, folders inside it gone), the folder itself never counted
    /// among those inside it.
    #[test]
    fn a_mail_folder_s_delete_says_what_is_done_even_when_it_stopped() {
        use sioul_sync::mailbox::Emptied;
        let name = || "Travaux".to_string();
        assert_eq!(folder_deleted_said(&Emptied::default(), None, name(), "INBOX.Travaux"), say("folder-deleted", &[("name", name())]));
        let three = Emptied { moved: 3, deleted: vec!["INBOX.Travaux".into()], labels: false };
        assert_eq!(folder_deleted_said(&three, None, name(), "INBOX.Travaux"), say("folder-deleted-with", &[("name", name()), ("n", "3".into())]));
        let labels = Emptied { moved: 0, deleted: vec!["Travaux".into()], labels: true };
        assert_eq!(folder_deleted_said(&labels, None, name(), "Travaux"), say("folder-deleted-labels", &[("name", name())]));
        let partly = Emptied { moved: 5, deleted: vec!["INBOX.Travaux.2025".into(), "INBOX.Travaux.2024".into()], labels: false };
        let said = folder_deleted_said(&partly, Some("The server said no.".into()), name(), "INBOX.Travaux");
        assert_eq!(said, ["The server said no.".to_string(), say("folder-delete-moved", &[("n", "5".into())]), say("folder-delete-gone", &[("n", "2".into())])].join(" "));
        assert_eq!(folder_deleted_said(&Emptied::default(), Some("No.".into()), name(), "INBOX.Travaux"), "No.", "nothing done: why alone");
        // Review-3 M12: the folder gone on the server, then its list here not saved: both said.
        let gone = Emptied { moved: 2, deleted: vec!["INBOX.Travaux".into()], labels: false };
        assert_eq!(folder_deleted_said(&gone, Some("Disk full.".into()), name(), "INBOX.Travaux"), [say("folder-deleted-with", &[("name", name()), ("n", "2".into())]), "Disk full.".to_string()].join(" "));
        let source = include_str!("backend.rs");
        // Review-3 M11: `tell`'s own line stays above it.
        assert!(source.contains("/// Says what became of something you did; it stays a while (`SAID_FOR`).\npub(crate) fn tell("), "tell keeps its doc line");
        let delete = source.split("fn delete_folder(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(delete.find("let display").unwrap() < delete.find("delete_folder_with_all(").unwrap(), "its name read before the list goes without it (M5)");
    }

    /// An account's or a calendar's sync problem is said with its kind (review 45, R45-1): the
    /// line itself set as `status_background` in the same closure as the status and right
    /// before it, so that a phone's status line gives it no bar of its own from its first
    /// moment, whether the accounts' view came before it or not. A sync's problem and its
    /// server's wait are such lines; a first fetch's count and drafts its server refused are
    /// news, said once, never held back (review 47, R47-2).
    #[test]
    fn a_sync_s_problem_is_said_with_its_kind() {
        assert!(said_in_background(&Err(SyncError::Network("timed out".into()))), "offline: on the card, no bar");
        assert!(said_in_background(&Err(SyncError::Login("Invalid credentials".into()))));
        assert!(said_in_background(&Err(SyncError::Wait { host: "imap.example.org".into(), until: 0, status: 0 })), "a server's wait: on the card, no bar");
        assert!(!said_in_background(&Ok(Report { drafts_refused: vec!["No such folder".into()], ..Report::default() })), "drafts refused: said once, the bar shows (R47-2)");
        assert!(!said_in_background(&Ok(Report::default())), "a routine fetch: the refresh button's tip");
        assert!(!said_in_background(&Ok(Report { first: true, new: vec![PathBuf::from("a")], ..Report::default() })), "a first fetch's count is news");
        let source = include_str!("backend.rs");
        let helper = source.split("pub(crate) fn set_status_background(qt: &QtThread, shared: &Shared, line: String) {").nth(1).expect("the helper").split("\n}\n").next().unwrap();
        assert_eq!(helper.matches("qt.queue(").count(), 1, "one closure");
        let (kind, said) = (helper.find("set_status_background(QString::from(&line))").unwrap(), helper.find("set_status(QString::from(&line))").unwrap());
        assert!(kind < said, "the kind, then the line");
        let mail = source.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        let closure = mail.split("let background = said_in_background(&result);").nth(1).expect("the mail's report knows its kind").split("});").next().unwrap();
        let kind = closure.find("if background {\n                sioul.as_mut().set_status_background(QString::from(&line));").expect("the kind set in the closure");
        assert!(kind < closure.find("sioul.as_mut().set_status(QString::from(&line));").unwrap(), "mail: the kind before the line, in the same closure");
        assert!(mail.contains("let refused_drafts = matches!(&result, Ok(report) if !report.drafts_refused.is_empty());"), "drafts refused known");
        assert!(mail.contains(" && !refused_drafts;\n"), "drafts refused never held back while a person's line is fresh (R47-2)");
        let pim = include_str!("pim.rs");
        let dav = pim.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<dav::Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(dav.contains("Err(_) => {\n            if !told {\n                set_status_background(qt, shared, line);"), "a calendar account's problem too, unless it answers « Sync now »");
        assert!(!dav.contains("set_status(qt, line)"), "never said without its kind");
    }

    /// Regression (15dg, 28 December 2026: « … le serveur est injoignable » stayed in the
    /// title bar after the account synced fine): a report that went through takes its own
    /// account's background line away, the kind and the line together; another account's
    /// line, or a line of the person's in other words, stays. Both reports, mail's and the
    /// calendars' and contacts', call the one helper on a sync that went through.
    #[test]
    fn an_account_s_problem_goes_once_it_syncs_again() {
        let down = "home: the server cannot be reached (timed out).";
        assert_eq!(gone(Some(down), down, down), (true, true), "its line, still said: both go");
        assert_eq!(gone(Some(down), "work: the server cannot be reached.", "work: the server cannot be reached."), (false, false), "another account's line stays");
        assert_eq!(gone(Some(down), "", "Saved."), (false, false), "the kind already gone, a line of the person's: stays");
        assert_eq!(gone(Some(down), down, "Saved."), (true, false), "its kind goes, the line said since stays");
        assert_eq!(gone(Some("Synced at 14:05"), "", ""), (false, false), "nothing to take away");
        assert_eq!(gone(None, down, down), (false, false), "its first report: nothing known before");
        assert_eq!(gone(Some(""), "", ""), (false, false));
        let source = include_str!("backend.rs");
        let helper = source.split("\npub(crate) fn problem_over(qt: &QtThread, was: Option<String>) {").nth(1).expect("the helper").split("\n}\n").next().unwrap();
        assert_eq!(helper.matches("qt.queue(").count(), 1, "one step");
        assert!(helper.find("set_status_background(QString::default())").unwrap() < helper.find("set_status(QString::default())").unwrap(), "the kind, then the line");
        let mail = source.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(mail.contains("let was = said_before(shared, &account.id, \"mail\", &line);\n    if result.is_ok() {\n        problem_over(qt, was);\n    }"), "mail: its own side's earlier line, gone through, goes");
        let pim = include_str!("pim.rs");
        let dav = pim.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<dav::Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(dav.contains("let was = crate::backend::said_before(shared, &account.id, \"dav\", &line);\n    if result.is_ok() {\n        crate::backend::problem_over(qt, was);\n    }"), "calendars and contacts: the same, their own side");
    }

    /// An account that does mail and calendars: one side's report that goes
    /// through takes out only its own side's problem, never the other's (the
    /// mail still down while the calendars sync, and the reverse); an account
    /// switched off forgets both sides.
    #[test]
    fn one_side_going_through_never_clears_the_other_s_problem() {
        let shared = Shared::default();
        let down = "home: the server cannot be reached (timed out).";
        assert_eq!(said_before(&shared, "home", "mail", down), None, "its first report");
        assert_eq!(said_before(&shared, "home", "dav", "Synced at 14:05"), None, "the other side's first");
        assert_eq!(said_before(&shared, "home", "dav", "Synced at 14:20"), Some("Synced at 14:05".to_string()), "the calendars' own line");
        assert_eq!(gone(said_before(&shared, "home", "dav", "Synced at 14:35").as_deref(), down, down), (false, false), "the calendars through: the mail's problem stays");
        assert_eq!(said_before(&shared, "home", "mail", "Synced at 14:40").as_deref(), Some(down), "the mail through: its own problem");
        assert_eq!(gone(Some(down), down, down), (true, true));
        assert_eq!(said_before(&shared, "work", "mail", "x"), None, "another account apart");
        forget_said(&shared, "home");
        assert!(shared.sync_lines.lock().unwrap().keys().all(|(account, _)| account == "work"), "switched off: both sides forgotten");
    }

    /// The person's own answer is never taken for a background line (review 47, R47-1): an act
    /// on an account meets its watcher's problem (the same refusal, the same sentence), and a
    /// phone folded it, the flag gone back with nothing said. `set_status`, and so `tell`,
    /// clears the kind before the line in one closure; on a phone a background line gives way to
    /// a line said through `tell` within 30 s, so that its bar is not cut short (R48-3); the read
    /// mark of a message opened, not an act of the person's, refused for its whole account, is
    /// said as a sync's line (R48-4).
    #[test]
    fn a_person_s_own_answer_is_never_a_background_line() {
        let shared = Shared::default();
        assert!(!said_lately(&shared), "nothing said yet");
        *shared.said_at.lock().unwrap() = Some(std::time::Instant::now());
        assert!(said_lately(&shared), "a line of the person's, fresh");
        *shared.said_at.lock().unwrap() = std::time::Instant::now().checked_sub(SAID_FOR + std::time::Duration::from_secs(1));
        assert!(!said_lately(&shared), "past its time");
        let source = include_str!("backend.rs");
        let own = source.split("\npub(crate) fn set_status(qt: &QtThread, line: String) {").nth(1).expect("the helper").split("\n}\n").next().unwrap();
        assert_eq!(own.matches("qt.queue(").count(), 1, "one closure");
        let (cleared, said) = (own.find("set_status_background(QString::default())").expect("the kind cleared"), own.find("set_status(QString::from(&line))").unwrap());
        assert!(cleared < said, "the kind cleared, then the line");
        let tell = source.split("\npub(crate) fn tell(qt: &QtThread, shared: &Shared, line: String) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(tell.contains("set_status(qt, line);") && !tell.contains("sioul.as_mut()"), "tell says through set_status");
        let background = source.split("pub(crate) fn set_status_background(qt: &QtThread, shared: &Shared, line: String) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(background.find("if cfg!(target_os = \"android\") && said_lately(shared) {\n        return;\n    }").unwrap() < background.find("qt.queue(").unwrap(), "a background line waits for the person's, on a phone (R48-3)");
        let mail = source.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(mail.contains("let quiet = held(cfg!(target_os = \"android\"), said_lately(shared), problem) && !refused_drafts;"), "a mail account's problem waits on a phone (R48-3)");
        assert!(mail.contains("} else {\n                sioul.as_mut().set_status_background(QString::default());\n            }\n            sioul.as_mut().set_status(QString::from(&line));"), "a mail report's news clears the kind");
        let reader = include_str!("mail.rs");
        let act = reader.split("\nfn act_now(qt: &QtThread, shared: &Arc<Shared>, account: Account, file: PathBuf, action: Action, asked: bool) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(act.contains("if asked || !folded(&e, card_problem) {"), "a button's refusal: the person's answer (and a message's own refusal, R48-4, R49-5)");
        assert!(act.contains("crate::backend::set_status_background(&qt, &shared, line);"), "the opening's read mark: a sync's line");
        assert!(reader.contains("Action::Read(_) | Action::Flag(_) => return act_now(qt, shared, account, file, action, true),"), "the reader's buttons ask");
        assert!(reader.contains("act_now(qt, shared, account, file, Action::Read(true), false);\n    false\n}"), "opening does not");
    }

    /// A sync's problem gives way to a line said lately only on a phone, where it has no bar of
    /// its own anyway (review 48, R48-3): a lasting problem's watcher reports once and then
    /// waits for the person, so on a computer a problem held back was never said in the title
    /// bar (gmail refused, met within 30 s of the start's line on agents' changes). A computer
    /// still lets a first fetch's count and a server's wait give way, as before review 47.
    #[test]
    fn a_sync_s_problem_waits_only_on_a_phone() {
        assert!(held(true, true, true), "a phone: a problem gives way to the line said lately");
        assert!(held(true, true, false), "a phone: news and waits too");
        assert!(!held(false, true, true), "a computer: a problem is said at once");
        assert!(held(false, true, false), "a computer: a first fetch's count and a wait give way, as before");
        assert!(!held(true, false, true) && !held(false, false, false), "nothing said lately: nothing waits");
        let source = include_str!("backend.rs");
        let background = source.split("pub(crate) fn set_status_background(qt: &QtThread, shared: &Shared, line: String) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(background.contains("if cfg!(target_os = \"android\") && said_lately(shared) {"), "a calendar's problem and the read mark's: held on a phone alone");
        assert!(!background.contains("if said_lately(shared) {"), "never on a computer");
        let mail = source.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(mail.contains("held(cfg!(target_os = \"android\"), said_lately(shared), problem)"), "a mail account's report: by `held`, on the device it runs on");
        assert!(!mail.contains("let quiet = said_lately(shared)"), "never held whatever the device");
    }

    /// « Sync now » pressed: each account's next report is the person's answer, said through
    /// `tell` (the kind cleared, the bar shown on a phone too, never held), offline, refused,
    /// timed out or done; the reports of syncs nobody asked stay background lines (the owner's
    /// decision on review 47's R47-4). Before, a phone showed « Refreshing… » and then nothing.
    #[test]
    fn sync_now_says_each_account_s_next_report_as_the_person_s_answer() {
        let start = 1_798_200_000_i64;
        let at = |seconds: i64| start + seconds;
        let mut asked = SyncAsked::default();
        assert!(!asked.answers("gmail", true, at(0)), "nothing asked: a background line");
        asked.ask(at(0));
        assert!(asked.answers("home", false, at(2)), "done: said");
        assert!(!asked.answers("home", false, at(60)), "its next report: a sync nobody asked");
        assert!(asked.answers("gmail", true, at(3)), "refused or offline: said");
        assert!(!asked.answers("work", false, at(4)), "done after another's trouble: that one stays in the bar");
        assert!(asked.answers("calendars", true, at(5)), "a second trouble: said too");
        assert!(asked.answers("slow", true, at(5 * 60)), "a sync timed out after four minutes: still said (R49-7)");
        assert!(!asked.answers("late", true, at(10 * 60)), "past ASKED_FOR: no longer an answer");
        assert!(!asked.answers("late", true, at(10 * 60 + 1)), "and forgotten");
        asked.ask(at(1000 - 300));
        assert!(asked.answers("home", false, at(1000 - 299)), "asked again: each answers again");
        assert!(!asked.answers("cards", false, at(1000 - 298)), "one « done » per press (R49-7)");
        assert!(asked.answers("gmail", true, at(1000 - 297)), "trouble after a « done »: said");
        // R49-1: the wall clock goes on while a phone sleeps, and the window put away forgets.
        asked.ask(at(1000));
        assert!(!asked.answers("gmail", true, at(1000 + 3 * 3600)), "unlocked hours later: no longer an answer");
        asked.ask(at(2000));
        asked.forget();
        assert!(!asked.answers("gmail", true, at(2001)), "put away: forgotten");
        asked.ask(at(3000));
        assert!(!asked.answers("gmail", true, at(2990)), "the clock put back before the press: no answer");
        let shared = Shared::default();
        assert!(!answers_asked(&shared, "gmail", true), "the window's own: nothing asked yet");
        shared.sync_asked.lock().unwrap().ask(jiff::Timestamp::now().as_second());
        assert!(answers_asked(&shared, "gmail", true) && !answers_asked(&shared, "gmail", true), "asked: once per account");
        let source = include_str!("backend.rs");
        let now = source.split("\n    fn sync_now(mut self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(now.find("asked.ask(jiff::Timestamp::now().as_second());").expect("asked") < now.find("crate::refresh::everything(").unwrap(), "asked before any watcher starts");
        let away = source.split("\n    fn going_away(mut self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(away.contains("asked.forget();"), "put away: the ask forgotten (R49-1)");
        let mail = source.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(mail.contains("let told = answers_asked(shared, &account.id, result.is_err() || refused_drafts);"), "mail: asked");
        assert!(mail.contains("} else if !quiet && !told {"), "mail: an answer is not said as a background line first");
        // R49-3: the answer said before the report's own news (the rules' lines, older mail
        // waiting for room), which follow it, as a calendar account's report does.
        let answered = mail.find("let told = answers_asked(shared, &account.id, result.is_err() || refused_drafts);\n    if told {\n        tell(qt, shared, line.clone());\n    }").expect("mail: told at once");
        assert!(answered < mail.find("crate::arrivals::in_window(qt, shared, &arrived, report.first);").unwrap(), "mail: the answer before the rules' lines");
        assert!(answered < mail.find("set_status(qt, say(\"sync-held-back\"").unwrap(), "mail: the answer before « older mail waits for room »");
        assert_eq!(mail.matches("tell(qt, shared, ").count(), 1, "mail: said once");
        let pim = include_str!("pim.rs");
        let dav = pim.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<dav::Report, SyncError>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        let told = dav.find("let told = crate::backend::answers_asked(shared, &account.id, problem || result.is_err());\n    if told {\n        tell(qt, shared, line.clone());").expect("calendars: told");
        assert!(told < dav.find("let changed = match result {").unwrap(), "calendars: the answer before the sync's news");
    }

    /// An account switched off forgets what its last sync said, its mail's and its calendars'
    /// (review 45, R45-2: an old refusal kept the warm dot on Accounts lit until a restart);
    /// every report keeps whether its problem lasts, which the dot counts (no offline spell).
    #[test]
    fn an_account_switched_off_says_nothing_of_its_last_sync() {
        let shared = Shared::default();
        shared.statuses.lock().unwrap().insert("gmail".into(), ("gmail: Google refused this password.".into(), true, true));
        shared.statuses.lock().unwrap().insert("home".into(), ("Synced at 14:05".into(), false, false));
        shared.dav_said.lock().unwrap().insert("gmail".into(), crate::busytime::DavSaid::Account("gmail: refused.".into()));
        forget_said(&shared, "gmail");
        assert!(!shared.statuses.lock().unwrap().contains_key("gmail"), "its line gone");
        assert!(!shared.dav_said.lock().unwrap().contains_key("gmail"), "its calendars' line gone");
        assert!(shared.statuses.lock().unwrap().contains_key("home"), "the others keep theirs");
        let source = include_str!("backend.rs");
        let enabled = source.split("fn set_account_enabled(mut self: Pin<&mut Self>, id: &QString, on: bool) -> QString {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(enabled.contains("if !on {\n            forget_said(&shared, &id);\n        }"), "switched off: forgotten");
        let removed = source.split("fn remove_account(mut self: Pin<&mut Self>, id: &QString, delete_mail: bool) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(removed.contains("forget_said(&shared, &id);") && !removed.contains("statuses.remove("), "removed: forgotten in the one place, its calendars' line too (R47-6)");
        let forgotten = removed.find("forget_said(&shared, &id);").unwrap();
        assert!(removed.find("control.stop();").unwrap() < forgotten, "removed: its mail's watcher stopped first");
        assert!(removed.find("pim::stop_dav_watcher(&shared, &id);").expect("its calendars' watcher stopped") < forgotten, "removed: its calendars' watcher stopped first (R48-6)");
        assert_eq!(removed.matches("pim::stop_dav_watcher(").count(), 1, "stopped in one place");
        let given = source.split("\nfn give_password(qt: &QtThread, shared: &Arc<Shared>, id: String, password: String, confirmed: String) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(given.contains("forget_said(&shared, &account.id);") && !given.contains("statuses.remove("), "a password given: its calendars' line in Agenda ⚙ goes too (R48-6)");
        // A hardening of 27 December 2026: only what the dialog named, beyond what it was given for, before the server is asked.
        let checked = given.find("sioul_sync::bound::not_confirmed(&account, &named)").expect("checked against what the dialog named");
        assert!(checked < given.find("sioul_sync::dav::test(").unwrap() && checked < given.find("sioul_sync::test(&account, &password)").unwrap(), "before any server is asked");
        assert!(given.contains("let tested = waiting.and_then(") && given.contains("sioul.as_mut().account_password_server(QString::from(&id), QString::from(&named));"), "refused, named to the dialog");
        for (name, file) in [("gmail.rs", include_str!("gmail.rs")), ("outlook.rs", include_str!("outlook.rs"))] {
            let code = file.split("\n#[cfg(test)]").next().unwrap();
            assert!(code.contains("forget_said(&shared, &account.id);") && !code.contains("statuses.remove("), "{name}: in the one place");
        }
        let lasting = "let lasting = result.as_ref().err().is_some_and(SyncError::is_lasting);";
        let mail = source.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<Report, SyncError>) {").nth(1).unwrap();
        assert!(mail.find(lasting).unwrap() < mail.find("statuses.insert(account.id.clone(), (line.clone(), problem, lasting))").unwrap(), "mail");
        let pim = include_str!("pim.rs");
        let dav = pim.split("\nfn reported(qt: &QtThread, shared: &Arc<Shared>, account: &Account, result: Result<dav::Report, SyncError>) {").nth(1).unwrap();
        assert!(dav.find(lasting).unwrap() < dav.find("statuses.insert(account.id.clone(), (line.clone(), problem, lasting))").unwrap(), "calendars");
        assert!(SyncError::Login(String::new()).is_lasting() && !SyncError::Network(String::new()).is_lasting(), "a refusal lasts, an offline spell does not");
    }

    /// The optional features (docs/features.md): each job of a feature asks it
    /// before doing anything of its own (letters' scans, the books, supplies'
    /// upkeep, the phone's money reader, the invoices' claim, Health's doses:
    /// their ticks, alarms and home card); the window's features are read off
    /// its thread at the start (no key written there, review 16 R16-4), and
    /// read again after a switch.
    #[test]
    fn each_feature_s_job_asks_it_first() {
        let asks = |source: &str, start: &str, feature: &str| {
            let body = source.split(start).nth(1).unwrap_or_else(|| panic!("{start}"));
            let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
            assert!(body.contains(feature), "{start} asks {feature}");
        };
        asks(include_str!("letters.rs"), "pub(crate) fn tick(", "Feature::Letters");
        asks(include_str!("books.rs"), "pub(crate) fn tick(", "Feature::Invoices");
        asks(include_str!("supplies.rs"), "pub(crate) fn upkeep(", "Feature::Supplies");
        asks(include_str!("ledger.rs"), "pub(crate) fn background_step(", "Feature::Budgets");
        asks(include_str!("projects.rs"), "pub(crate) fn keep_invoices(", "Feature::Invoices");
        let health = include_str!("health.rs");
        for start in ["pub(crate) fn tick(", "pub(crate) fn alarms_coming(", "pub(crate) fn card_doses("] {
            asks(health, start, "health_on()");
        }
        let alarms = health.split("pub(crate) fn alarms_coming(").nth(1).unwrap();
        assert!(alarms.find("health_on()").unwrap() < alarms.find("load_known()").unwrap() && alarms.contains("return Some(\"[]\".to_string())"), "off: an empty plan takes the alarms away");
        let source = include_str!("backend.rs");
        let start = source.split("                migrate_at_start();\n").nth(1).unwrap();
        assert!(!start.split("features_now(&later)").next().unwrap().contains("keep_seen("), "no key written at a start");
        assert!(source.contains("crate::spawn_named(\"features\""), "read on a thread of its own");
    }

    /// Send pressed, then its window closed before the answer: what stops it, or the security
    /// key it needs, said on the status line (review 12 R12-3); what the last run left waiting
    /// on the drafts' line besides saves, said at the start, never done (R12-4).
    #[test]
    fn a_send_whose_window_closed_is_said_on_the_status_line() {
        let source = include_str!("backend.rs");
        let send = source.split("        Order::Send { id } => {\n").nth(1).unwrap().split("\n        Order::Discard").next().unwrap();
        assert!(send.contains("drafts_writer.closing(&id)"), "asked of the line");
        assert!(send.find("mail::send(").unwrap() < send.find("drafts_writer.closing(&id)").unwrap(), "read once Send has run (review 13 R13-4)");
        assert!(send.contains("\"compose-send-closed\"") && send.contains("\"compose-send-closed-key\""), "both said");
        assert!(source.contains("compose-kept-{what}"), "the unfinished orders said by their kind");
        let tr = sioul_core::i18n::Translator::new("en");
        for what in ["send", "attach", "detach", "discard"] {
            assert!(!tr.text(&format!("compose-kept-{what}"), None).starts_with("compose-"), "{what} has its words");
        }
    }

    /// What the last run left undone is said in one line at the start, never one line over
    /// another (review 13 R13-2): the settings, the drafts' last words, then a Send first, each
    /// kind once and each draft named once, by its subject.
    #[test]
    fn what_the_last_run_left_undone_is_said_in_one_line() {
        use crate::draftswriter::KeptSave;
        let kept = |id: &str, what: &str| KeptSave { id: id.into(), edit: String::new(), stamp: None, what: what.into() };
        let subject = |id: &str| format!("<{id}>");
        assert_eq!(kept_line(None, &[], &[], subject), "", "nothing left: nothing said");
        let line = kept_line(Some("SETTINGS.".into()), &[kept("c", "")], &[kept("b", "attach"), kept("a", "send"), kept("b", "attach"), kept("a", "send")], subject);
        let send = say("compose-kept-send", &[("drafts", "<a>".into())]);
        let attach = say("compose-kept-attach", &[("drafts", "<b>".into())]);
        let dropped = say("compose-kept-dropped", &[("drafts", "<c>".into())]);
        assert_eq!(line, format!("SETTINGS. {dropped} {send} {attach}"), "every part kept, a Send before an attach");
        assert_eq!(line.matches("<a>").count(), 1, "each draft named once");
        let two = kept_line(None, &[], &[kept("a", "send"), kept("b", "send")], subject);
        assert_eq!(two, say("compose-kept-send", &[("drafts", "<a>, <b>".into())]), "two drafts sent: both named");
    }

    /// The row "Your own health" (Settings ▸ AI agents) is written on the settings' writer, never
    /// on the window's thread (review F2 of 22 December 2026): into the persons' store, with
    /// whether the sharing can bring a lost list back read from the memory's file
    /// (`share::persons_rebuildable`), never the keyring nor the sharing's folder (`share::vault`).
    #[test]
    fn your_own_health_is_written_by_the_settings_writer() {
        let source = include_str!("backend.rs");
        let written = source.split("\nfn write_setting(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(written.contains("sioul_core::agents::OWN_HEALTH_KEY") && written.contains("set_own_health_by_hand(") && written.contains("persons_rebuildable()"), "on the writer");
        let change = source.split("fn change_setting(mut self: Pin<&mut Self>").nth(1).unwrap().split("\n    fn forced_theme(").next().unwrap();
        assert!(!change.contains("set_own_health_by_hand(") && !change.contains("persons_rebuildable("), "never on the window's thread");
        let share = include_str!("share.rs");
        let rebuildable = share.split("fn persons_rebuildable(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(!rebuildable.contains("vault(") && !rebuildable.contains("key(") && !rebuildable.contains("attach"), "no keyring, no folder attached");
    }

    /// An availability saved from Agenda ⚙ is written by the settings' writer, never on the
    /// window's thread (implementer 14's left-over): the invokable only asks the writer; the
    /// writer saves it and tells the window with its token.
    #[test]
    fn an_availability_is_saved_by_the_settings_writer() {
        let source = include_str!("backend.rs");
        let invokable = source.split("    fn save_availability(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(invokable.contains("settings_writer.ask(") && invokable.contains("AVAILABILITY_SAVE"), "{invokable}");
        assert!(!invokable.contains("servers::save_availability"), "nothing written there");
        let written = source.split("\nfn write_setting(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let arm = written.split("(AVAILABILITY_SAVE, config::SettingValue::Text(text)) => {").nth(1).unwrap().split("\n        }\n").next().unwrap();
        assert!(arm.contains("servers::save_availability_answered(&text)") && arm.contains("\"availability-saved\"") && arm.contains("\"token\": order.raw"), "{arm}");
    }

    /// A model of task saved from the rule editor is written by the settings' writer, never on
    /// the window's thread (the owner's rule of 15 December 2026): the invokable only asks the
    /// writer and answers nothing; the writer saves it over the stored model and tells the
    /// window with its token, the editor's choices read again there; the editor waits for it.
    #[test]
    fn a_rule_model_is_saved_by_the_settings_writer() {
        let source = include_str!("backend.rs");
        let invokable = source.split("    fn save_rule_model(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(invokable.starts_with(", token: &QString, model: &QString) {"), "{invokable}");
        assert!(invokable.contains("settings_writer.ask(") && invokable.contains("RULE_MODEL_SAVE"), "{invokable}");
        assert!(!invokable.contains("wiring::save_model"), "nothing written there");
        let written = source.split("\nfn write_setting(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let arm = written.split("(RULE_MODEL_SAVE, config::SettingValue::Text(text)) => {").nth(1).unwrap().split("\n        }\n").next().unwrap();
        assert!(arm.contains("crate::wiring::save_model(&text)") && arm.contains("crate::wiring::choices(shared)") && arm.contains("rule_model_saved("), "{arm}");
        let editor = include_str!("../qml/RuleEditor.qml");
        assert!(editor.contains("form.sioul.saveRuleModel(form.modelAsked, ") && editor.contains("function onRuleModelSaved(token, answer)"), "the editor asks, then waits for the answer");
        assert!(!editor.contains("JSON.parse(form.sioul.saveRuleModel("), "never an answer read at once");
    }

    /// The invoices' client picker asks who may be billed off the window's thread (review 84
    /// R84-7): no invokable reads the profiles' file or the store there; `ask("invoice-clients")`
    /// lists them, and the editor asks it.
    #[test]
    fn the_invoices_client_picker_reads_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        assert!(!source.contains(&["fn invoice", "_clients("].concat()), "no invokable left");
        let arm = source.split("            \"invoice-clients\" => {").nth(1).expect("the ask's arm").split("\n            }\n").next().unwrap();
        assert!(arm.contains("Arc::new(move || crate::invoices::client_choices(&shared, &query))"), "{arm}");
        let editor = include_str!("../qml/InvoiceEditor.qml");
        assert!(editor.contains("kind: \"invoice-clients\"") && !editor.contains(&["sioul.invoice", "Clients(clientField"].concat()), "the editor asks");
    }

    /// The window's font (Settings ▸ Display ▸ « Police », 15cc): the core's choices and the
    /// window's fonts agree; each face's files are in the window's resources and on disk, its
    /// licence beside them and in NOTICES.md; the window is told the family to draw in; the
    /// font is added off the window's thread before the window is told (the settings' writer,
    /// the configuration's listener), and at the start before the warm-up's thread reads the
    /// fonts, never on the window's thread once it runs.
    #[test]
    fn the_window_s_font_is_carried_and_added_before_the_window_draws_in_it() {
        let faces: Vec<&str> = crate::FACES.iter().map(|(face, _, _)| *face).collect();
        assert_eq!(std::iter::once("system").chain(faces.iter().copied()).collect::<Vec<_>>(), sioul_core::config::Reading::FACES, "the core's choices are the window's fonts");
        assert_eq!((crate::face_family("atkinson"), crate::face_family("opendyslexic"), crate::face_family("system"), crate::face_family("comic")), ("Atkinson Hyperlegible Next", "OpenDyslexic", "", ""));
        let qrc = include_str!("../fonts/fonts.qrc");
        let notices = include_str!("../../../NOTICES.md");
        let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts");
        for (face, family, files) in crate::FACES {
            assert_eq!(files.len(), 3, "{face}: regular, bold and italic");
            for file in files {
                assert!(qrc.contains(&format!("<file>{file}</file>")), "{file} in fonts.qrc");
                assert!(fonts.join(file).metadata().is_ok_and(|m| m.len() > 10_000), "{file} on disk");
            }
            let licence = format!("LICENSE-{}", family.replace(' ', ""));
            assert!(std::fs::read_to_string(fonts.join(&licence)).is_ok_and(|t| t.contains("SIL Open Font License, Version 1.1")), "{licence}");
            assert!(notices.contains(&format!("**{family}**")) && notices.contains(&format!("`{licence}`")), "{family} in NOTICES.md");
        }
        let source = include_str!("backend.rs");
        let reading = source.split("\npub(crate) fn reading_json() -> String {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(reading.contains("\"face_family\": crate::face_family(face)"), "the window told the family");
        let written = source.split("\nfn write_setting(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(written.find("face_ready();").is_some_and(|at| at < written.find("let reading = reading_json();").unwrap()), "added on the writer, before the window is told");
        let changes = include_str!("changes.rs");
        assert!(changes.find("crate::backend::face_ready();").is_some_and(|at| at < changes.find("(crate::backend::reading_json(), crate::backend::tag_looks_json())").unwrap()), "added on the listener, before the window is told");
        let lib = include_str!("lib.rs");
        let run = lib.split("add_face(looks_read.face(), false);").nth(1).unwrap();
        assert!(run.find("warm_up();").is_some_and(|at| at < run.find("timing(\"the application made\")").unwrap()), "at the start, before the warm-up's thread");
        let init = source.split("// Emoji follow Settings ▸ Display from before the window's first text").nth(1).unwrap().split("set_reading(").next().unwrap();
        assert!(!init.contains("face_ready("), "never on the window's thread");
        assert_eq!((source.matches("\n        face_ready();\n").count(), changes.matches("\n            crate::backend::face_ready();\n").count()), (1, 1), "the writer and the listener alone");
        // Not on the listener once closing has begun (review 86 R86-4): `flush` says so first.
        assert!(changes.find("if !shared.closing.load(Ordering::SeqCst) {").is_some_and(|at| at < changes.find("crate::backend::face_ready();").unwrap()), "the listener skips it at closing");
        let flush = source.split("fn flush(self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(flush.find("closing.store(true, Ordering::SeqCst);").is_some_and(|at| at < flush.find("settle_settings(").unwrap()), "said before anything closes");
    }

    /// The kept reading's copy for the next start is written at most every ten minutes while
    /// the window runs, and at once when Sioul is put away or closes, on a thread of its own
    /// (`work::keep_copy_now`); closing waits two seconds at most for it.
    #[test]
    fn the_kept_reading_s_copy_is_written_when_put_away_and_at_closing() {
        let source = include_str!("backend.rs");
        let away = source.split("\n    fn going_away(mut self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(away.contains("crate::work::keep_copy_now(&self.shared());"), "put away: at once");
        let flush = source.split("fn flush(self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        let (asked, waited) = (flush.find("let copied = crate::work::keep_copy_now(&self.shared());").expect("closing: asked"), flush.find("copied.recv_timeout(std::time::Duration::from_secs(2));").expect("closing: waited for"));
        assert!(asked < waited, "asked first, waited for at the end");
        let work = include_str!("work.rs");
        let now = work.split("\npub(crate) fn keep_copy_now(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(now.contains("crate::spawn_named(\"kept-copy\"") && now.contains("kept.snapshot_now()"), "on a thread of its own");
        assert_eq!(sioul_core::kept::SAVE_EVERY, std::time::Duration::from_secs(600));
        // Asked: said done on its channel, written or not (never in the tests).
        let shared = Arc::new(Shared::default());
        assert!(crate::work::keep_copy_now(&shared).recv_timeout(std::time::Duration::from_secs(10)).is_ok());
    }

    /// A setting changed from the window is written by the settings' writer (io-threads #5, the
    /// queue's step 9): `change_setting` writes nothing itself, every write goes through
    /// `write_setting` on the writer's thread, and closing waits for the writer first.
    #[test]
    fn the_window_never_writes_a_setting_itself() {
        let source = include_str!("backend.rs");
        let change = source.split("fn change_setting(mut self: Pin<&mut Self>").nth(1).unwrap().split("\n    fn forced_theme(").next().unwrap();
        for writer in ["settings::change(", "rename_category(", "save_api_key(", "change_folder(", "check_notes_folder(", "notes_in_documents("] {
            assert!(!change.contains(writer), "{writer} on the window's thread");
        }
        assert!(change.contains("settings_writer.ask("), "handed to the writer");
        // The two switches kept in the view's state are said written too, so that a page
        // showing them as asked lets them go (implementer 10, no flick).
        assert_eq!(change.matches("told();").count(), 2, "each view-state switch is said written");
        assert!(change.contains("setting_written(QString::from(&key), QString::default())"), "said written, with no problem");
        let written = source.split("\nfn write_setting(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(written.contains("sioul_core::settings::change(") && written.contains("setting_written("), "written there, the window told");
        let flush = source.split("fn flush(self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(flush.contains("settle_settings(") && flush.find("settle_settings(").unwrap() < flush.find("taskwrites::wait_idle").unwrap(), "closing waits for the settings first");
        // What is still waiting then, or when a phone puts Sioul away, kept for the next start (review 10 R10-5).
        let settle = source.split("\nfn settle_settings(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(settle.contains("keep_waiting("), "kept on disk");
        let away = source.split("    fn going_away(mut self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(away.contains("settle_settings(") && away.find("settle_settings(").unwrap() < away.find("share::closing(").unwrap(), "put away: the settings before the sharing's lock");
        assert!(source.contains("settingswriter::take_kept(&settings_kept_path(), &config_path(), settings_shared, kept_locally)"), "asked again at the start, over the same configuration");
        let start = source.split("crate::spawn_named(\"backend\", move || {\n                // The settings the last run").nth(1).unwrap();
        assert!(start.find("take_kept(").unwrap() < start.find("migrate_at_start();").unwrap(), "taken before the migrations write the file (review 12 R12-1)");
    }

    /// « Pas maintenant » and « Pas aujourd'hui » read and write today's file on a thread of their
    /// own, never the window's, and so does their « Annuler » (review 32 R32-6).
    #[test]
    fn not_now_and_not_today_write_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        for head in ["    fn not_now(self: Pin<&mut Self>, uid: &QString) {", "    fn not_today(self: Pin<&mut Self>, uid: &QString) {"] {
            let body = source.split(head).nth(1).unwrap().split("\n    }\n").next().unwrap();
            assert!(body.contains("crate::spawn_named(") && !body.contains("Today::"), "{head}: {body}");
        }
        let work = include_str!("work.rs");
        let undo = work.split("\nfn resumed_off_thread(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(undo.contains("crate::spawn_named(") && undo.contains("resume_now_all("), "{undo}");
        assert_eq!(work.matches("offer_back_quietly(qt, shared, line, move |qt, shared| resumed_off_thread(qt, shared, &each))").count(), 2, "both Undos");
    }

    /// The drafts' saves, files attached or taken off, a draft closed and what
    /// other applications handed go to the drafts' writer; the window's side of
    /// each reads no draft (io-threads audit #6, #7; the queue's step 10), and
    /// the start's do-not-disturb is followed on the pauses' own thread.
    #[test]
    fn the_window_never_writes_a_draft_itself() {
        let source = include_str!("backend.rs");
        let body = |head: &str| source.split(head).nth(1).unwrap().split("\n    }\n").next().unwrap().to_string();
        // Send, Discard and the key's PIN too: on the drafts' line, after the draft's own writes,
        // never waited for on the window's thread (review 11 R11-1).
        for head in ["fn save_draft(self: Pin<&mut Self>", "fn attach(self: Pin<&mut Self>", "fn detach(self: Pin<&mut Self>", "fn draft_closed(self: Pin<&mut Self>", "fn send(self: Pin<&mut Self>", "fn discard(self: Pin<&mut Self>", "fn sign_and_send(self: Pin<&mut Self>"] {
            let said = body(head);
            assert!(said.contains("ask_draft("), "{head}: handed to the drafts' writer");
            for writer in ["mail::save_draft(", "mail::attach(", "mail::detach(", "mail::closed(", "mail::send(", "mail::discard(", "Draft::by_id(", "securitykey::", ".settle(", ".flush("] {
                assert!(!said.contains(writer), "{head}: {writer} on the window's thread");
            }
        }
        // Closing writes the drafts' last saves on their writer, three seconds at most, the rest
        // kept for the next start (review 11 R11-3: `settle_drafts`).
        let flush = body("fn flush(self: Pin<&mut Self>) {");
        let settle = source.split("\nfn settle_drafts(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(flush.contains("settle_drafts(") && settle.contains("drafts_writer.flush(") && settle.contains("keep_saves("), "closing writes the drafts' last saves");
        let outside = include_str!("outside.rs");
        let take = outside.split("pub(crate) fn take(sioul: Pin<&mut Sioul>) {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(take.contains("Order::Take") && !take.contains("Incoming::here") && !take.contains("load_config"), "what was handed is read on the drafts' writer");
        let pauses = include_str!("pauses.rs");
        let tick = pauses.split("pub(crate) fn tick(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(tick.find("spawn_named(").unwrap() < tick.find("everywhere::started(").unwrap(), "the do-not-disturb followed off the window's thread");
    }

    /// Where a setting lives is found by an ask's own thread, never by a read of the
    /// configuration on the window's thread; Settings is said "settings", never "" (an answer
    /// not made yet).
    #[test]
    fn where_a_setting_lives_is_found_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let door = source.split("    fn setting_page(&self, key: &QString) -> QString {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(door.contains("asked::ask(") && !door.contains("load_config("), "{door}");
        assert_eq!(setting_page_of("no.such.key"), "settings");
    }

    /// A burst of mail reports makes the views once (`settled`): five calls
    /// within the wait, one run; a call after it, another.
    #[test]
    fn a_burst_of_reports_makes_the_views_once() {
        use std::sync::atomic::AtomicUsize;
        let waiting = Arc::new(AtomicBool::new(false));
        let runs = Arc::new(AtomicUsize::new(0));
        let call = || {
            let runs = Arc::clone(&runs);
            settled(&waiting, std::time::Duration::from_millis(200), move || {
                runs.fetch_add(1, Ordering::SeqCst);
            })
        };
        assert!(call(), "the first begins the wait");
        for _ in 0..4 {
            assert!(!call(), "the others join it");
        }
        let began = std::time::Instant::now();
        while runs.load(Ordering::SeqCst) == 0 && began.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1, "five reports: once");
        assert!(call(), "after it, a new wait");
        while runs.load(Ordering::SeqCst) == 1 && began.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    /// The views' making notes each account's mail as it reads it: the
    /// account's first report with its Maildir as read finds it unchanged; a
    /// message come since, changed.
    #[test]
    fn the_views_note_the_mail_they_read() {
        let root = std::env::temp_dir().join(format!("sioul-views-seen-{}", std::process::id()));
        for part in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(root.join(part)).unwrap();
        }
        let account = format!("views-seen-{}", std::process::id());
        assert!(!mail_unchanged(&account, &root), "nothing noted: changed");
        assert!(mail_unchanged(&account, &root), "noted, the same");
        // A message come: the folder's time moves (a second later, for coarse clocks).
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(root.join("new").join("1797000000.M1P1.here"), "Subject: x\r\n\r\n").unwrap();
        assert!(!mail_unchanged(&account, &root), "a message come: changed");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A long mail look never holds another job (17 December 2026: Settings and the
    /// tasks felt stuck while the mail job took tens of seconds): a job asked while the
    /// mail job runs gets its own thread and answers at once.
    #[test]
    fn another_job_answers_while_a_long_mail_job_runs() {
        let shared = Arc::new(Shared::default());
        let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let (entered, mail_began) = std::sync::mpsc::channel::<()>();
        let held = Arc::clone(&gate);
        coalesced(&shared, "mail", |s| &s.mail_job, move |_| {
            let _ = entered.send(());
            let (open, opened) = &*held;
            let mut open = open.lock().unwrap();
            while !*open {
                open = opened.wait(open).unwrap();
            }
        });
        mail_began.recv_timeout(std::time::Duration::from_secs(60)).expect("the mail job began");
        let (answered, answer) = std::sync::mpsc::channel::<()>();
        coalesced(&shared, "now", |s| &s.now_job, move |_| {
            let _ = answered.send(());
        });
        let got = answer.recv_timeout(std::time::Duration::from_secs(30));
        assert!(shared.mail_job.busy(), "the mail job still runs");
        {
            let (open, opened) = &*gate;
            *open.lock().unwrap() = true;
            opened.notify_all();
        }
        got.expect("the other job answered while the mail job ran");
    }

    /// One change, one run (`coalesced`): a job asked once runs once; asked
    /// ten times while a run goes on, it runs once more after it, with
    /// everything asked meanwhile, never once per ask; and each run says who
    /// asked it (`perf::Askers`), here this test's two places.
    #[test]
    fn a_job_asked_many_times_while_it_runs_runs_once_more() {
        use std::sync::atomic::AtomicUsize;
        let shared = Arc::new(Shared::default());
        let runs = Arc::new(AtomicUsize::new(0));
        // The first run waits here until the asks are made.
        let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let (entered, first) = std::sync::mpsc::channel::<()>();
        let entered = Arc::new(Mutex::new(entered));
        let ask = || {
            let (runs, gate, entered) = (Arc::clone(&runs), Arc::clone(&gate), Arc::clone(&entered));
            coalesced(&shared, "test", |s| &s.ties_job, move |_| {
                if runs.fetch_add(1, Ordering::SeqCst) == 0 {
                    let _ = entered.lock().map(|e| e.send(()));
                    let (open, opened) = &*gate;
                    let mut open = open.lock().unwrap();
                    while !*open {
                        open = opened.wait(open).unwrap();
                    }
                }
            });
        };
        let rest = || {
            let began = std::time::Instant::now();
            while shared.ties_job.busy() && began.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        ask();
        first.recv_timeout(std::time::Duration::from_secs(60)).expect("the first run began");
        for _ in 0..10 {
            ask();
        }
        assert_eq!(shared.ties_job.asked_by.take().1, 10, "the ten asks made meanwhile, counted for the next run's line");
        {
            let (open, opened) = &*gate;
            *open.lock().unwrap() = true;
            opened.notify_all();
        }
        rest();
        assert_eq!(runs.load(Ordering::SeqCst), 2, "ten asks while it ran: one run more");
        ask();
        rest();
        assert_eq!(runs.load(Ordering::SeqCst), 3, "asked once at rest: once");
    }

    /// The issue of 9 December 2026 (a Yahoo account said its password was
    /// refused, and Accounts offered no Password…): a refused password stays
    /// wanted through whatever its sync says next, short of going through:
    /// the connection lost after "Sync now", the server asking to wait, a
    /// command refused, the keyring silent. It goes once a sync goes through
    /// or a password is given. None kept here is wanted the same way.
    #[test]
    fn a_refused_password_stays_wanted_until_a_sync_goes_through() {
        use sioul_sync::AppPasswords;
        let mut wanted = BTreeSet::new();
        let yahoo = SyncError::AppPassword(AppPasswords::Yahoo, "[AUTHENTICATIONFAILED] LOGIN Invalid credentials".into());
        note_wanted(&mut wanted, "yahoo", Some(&yahoo));
        assert!(wanted.contains("yahoo"));
        for later in [
            SyncError::Network("connection reset".into()),
            SyncError::Wait { host: "imap.mail.yahoo.com:993".into(), until: 0, status: 0 },
            SyncError::Server("[UNAVAILABLE] try later".into()),
            SyncError::Keyring("no answer".into()),
            SyncError::Disk("full".into()),
        ] {
            note_wanted(&mut wanted, "yahoo", Some(&later));
            assert!(wanted.contains("yahoo"), "still wanted after {later:?}");
        }
        // After a restart, the refusal kept said again (`hostclock`): still wanted.
        note_wanted(&mut wanted, "yahoo", Some(&SyncError::Login("[AUTHENTICATIONFAILED] LOGIN Invalid credentials".into())));
        assert!(wanted.contains("yahoo"));
        // Went through: no longer.
        note_wanted(&mut wanted, "yahoo", None);
        assert!(!wanted.contains("yahoo"));
        // Another error alone never makes it wanted.
        note_wanted(&mut wanted, "home", Some(&SyncError::Network("timed out".into())));
        assert!(!wanted.contains("home"));
        note_wanted(&mut wanted, "home", Some(&SyncError::NoPassword));
        assert!(wanted.contains("home"));
    }

    /// A password refused by a request other than the account's sync (the
    /// sending server's 535 while the inbox's connection stays open, a
    /// search, another process), or kept refused across a restart: the
    /// account's card offers its password all the same, prominently, until
    /// the refusal is lifted.
    #[test]
    fn an_account_refused_by_any_request_is_offered_its_password() {
        let shared = Shared::default();
        let mut account = Account::imap("relogin-any", "relogin-any@yahoo.example", "imap.mail.yahoo.com", 9932, Security::Tls, None);
        account.smtp_host = Some("smtp.mail.yahoo.com".into());
        account.smtp_port = Some(4652);
        let config = Config { accounts: vec![account], ..Config::default() };
        let synced: BTreeMap<String, (String, bool, bool)> = [("relogin-any".to_string(), ("Synced at 14:05".to_string(), false, false))].into();
        let card = |wanted: &BTreeSet<String>| {
            let views = view::accounts(&config, tr(), &synced, wanted);
            (views[0].password_based, views[0].password_wanted)
        };
        assert_eq!(card(&passwords_wanted(&shared, &config)), (true, false), "offered, quietly");
        sioul_sync::hostclock::refused("smtp.mail.yahoo.com:4652", "relogin-any@yahoo.example", "(#AUTH005) Too many bad auth attempts.");
        assert_eq!(card(&passwords_wanted(&shared, &config)), (true, true), "offered prominently, its inbox synced or not");
        sioul_sync::hostclock::forgive_host("smtp.mail.yahoo.com:4652");
        assert_eq!(card(&passwords_wanted(&shared, &config)), (true, false));
        // Its sync's own refusal, noted in memory, the same.
        want_password(&shared, "relogin-any", Some(&SyncError::Login("Invalid credentials".into())));
        assert_eq!(card(&passwords_wanted(&shared, &config)), (true, true));
        want_password(&shared, "relogin-any", None);
        assert_eq!(card(&passwords_wanted(&shared, &config)), (true, false));
    }

    /// Settings that do not read for a moment (a copy held by an antivirus,
    /// a lock refused) keep the accounts they said when they last read, and
    /// are read again at the next ask; never the defaults, which made the
    /// Accounts page say "No account yet" while three accounts synced (issue
    /// #6). Said not to read all the same: nothing is taken away on them.
    #[test]
    fn settings_that_do_not_read_for_a_moment_keep_their_accounts() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("settings-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        TEST_CONFIG.with(|own| *own.borrow_mut() = Some(path.clone()));
        let account = |id: &str| format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"{id}@example.org\"\nhost = \"imap.example.org\"\n\n");
        let ids = || load_config().accounts.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        std::fs::write(&path, account("home")).unwrap();
        assert_eq!(ids(), ["home"]);
        std::fs::write(&path, "[[account]\nid = ").unwrap();
        assert_eq!(ids(), ["home"], "as it last read");
        assert!(config_read().is_none(), "not read: nothing taken away on its word");
        std::fs::write(&path, account("home") + &account("work")).unwrap();
        assert_eq!(ids(), ["home", "work"], "read again at the next ask");
        assert!(config_read().is_some());
        TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A test's own settings (`TEST_CONFIG`) are read on its thread alone: the
    /// words they make never become the words of the whole process
    /// (`words::current`), which every other test's mail index is stamped with.
    #[test]
    fn a_test_s_own_settings_leave_the_process_s_words_as_they_were() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("settings-words-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n\n[words.codes.code]\nadd = [\"zorvexcode\"]\n").unwrap();
        TEST_CONFIG.with(|own| *own.borrow_mut() = Some(path.clone()));
        let config = load_config();
        assert!(sioul_core::words::Words::of(&config).codes.code.iter().any(|w| w == "zorvexcode"), "read on this thread");
        assert!(!sioul_core::words::current().codes.code.iter().any(|w| w == "zorvexcode"), "never the process's words");
        TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A settings file whose text does not parse (a hand edit with a
    /// mistake, a file from a newer device) is remembered so under its stamp:
    /// not parsed again at each ask, its last good settings given meanwhile,
    /// and read again once its size or time moves (review of 0.3.0, W3).
    #[test]
    fn settings_that_do_not_parse_are_not_parsed_again_until_they_change() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("settings-broken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        TEST_CONFIG.with(|own| *own.borrow_mut() = Some(path.clone()));
        let account = |id: &str| format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"{id}@example.org\"\nhost = \"imap.example.org\"\n\n");
        let ids = || load_config().accounts.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        let now = std::time::SystemTime::now();
        let write_at = |text: &str, ago: u64| {
            std::fs::write(&path, text).unwrap();
            let time = now - std::time::Duration::from_secs(ago);
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        };
        write_at(&account("home"), 30);
        assert_eq!(ids(), ["home"]);
        let both = account("home") + &account("work");
        let broken = both.replacen("[[account]]", "[[account]}", 1);
        assert_eq!(broken.len(), both.len());
        write_at(&broken, 20);
        assert_eq!(ids(), ["home"], "as it last read");
        assert!(config_read().is_none());
        // The same size and time, another text: a file parsed again would
        // now read; one remembered under its stamp does not.
        write_at(&both, 20);
        assert_eq!(ids(), ["home"], "not parsed again under the same stamp");
        assert!(config_read().is_none());
        write_at(&both, 10);
        assert_eq!(ids(), ["home", "work"], "read again once its time moved");
        assert!(config_read().is_some());
        TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The first read of a start that fails (the likeliest moment for an
    /// antivirus to hold the file) is not cached either: once the file reads,
    /// its accounts are there, though its size and time did not move (review
    /// of windows-2, W2).
    #[cfg(unix)]
    #[test]
    fn a_first_read_that_fails_is_not_kept_as_no_account() {
        use std::os::unix::fs::PermissionsExt;
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("settings-first-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        TEST_CONFIG.with(|own| *own.borrow_mut() = Some(path.clone()));
        std::fs::write(&path, "[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"home@example.org\"\nhost = \"imap.example.org\"\n").unwrap();
        // Settled: older than the two seconds a stamp is not trusted.
        let settled = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(settled).unwrap();
        let ids = || load_config().accounts.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Run as a user that reads every file (root): the refusal cannot be made here.
        if std::fs::read(&path).is_err() {
            assert!(ids().is_empty(), "not read, nothing read before: no account");
            assert!(config_read().is_none());
        }
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(ids(), ["home"], "read at the next ask, its size and time the same");
        assert!(config_read().is_some());
        TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Finding an address's servers, looking at what a server offers,
    /// adding an account (its sign-ins) and answering an invitation (its
    /// sending) wait on the network, up to `discover::WHOLE` for a search:
    /// each runs on a thread of its own, never the window's.
    #[test]
    fn discovery_and_sign_ins_stay_off_the_window_s_thread() {
        let backend = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/backend.rs")).unwrap();
        for (function, waits) in [
            ("fn find_servers(mut self: Pin<&mut Self>", "sioul_sync::discover(&address)"),
            ("fn scout_account(mut self: Pin<&mut Self>", "sioul_sync::scout::scout("),
            ("fn add_mail(qt: &QtThread", "sioul_sync::send::test(&account"),
            ("fn answer_invitation(mut self: Pin<&mut Self>", "pim::answer("),
        ] {
            let start = backend.find(function).unwrap_or_else(|| panic!("{function}"));
            let spawned = ["std::thread::spawn", "spawn_named("].iter().filter_map(|t| backend[start..].find(t)).min().unwrap_or_else(|| panic!("{function}: a thread of its own"));
            let waited = backend[start..].find(waits).unwrap_or_else(|| panic!("{function}: {waits}"));
            assert!(spawned < waited, "{function}: {waits} runs off the window's thread");
        }
    }

    /// Settings, the pages' ⚙ and Accounts are read off the window's thread
    /// (issue #4: a slow Windows computer's window stood grey for a minute
    /// while Settings read every task list, the keyring and the sealed files):
    /// none of their files calls a slow reader itself, but through `Asked.qml`,
    /// whose `direct` is a stand-in's (the window's tests) alone.
    #[test]
    fn settings_are_read_off_the_window_s_thread() {
        let qml = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml");
        let readers = ["sioul.settings(", "sioul.devices(", "sioul.shareStatus(", "sioul.shareCandidates(", "sioul.reachesView(", "sioul.appNotesSetup(", "sioul.agendasSetup("];
        for file in ["ParametersPage.qml", "SettingsPanel.qml", "AccountsPage.qml", "VaultCard.qml", "ReachesTab.qml", "DevicesTab.qml", "SharePanel.qml", "AgendasSetup.qml", "ConflictMatrix.qml", "TaskListsSetup.qml", "AppNotesSetup.qml"] {
            let text = std::fs::read_to_string(qml.join(file)).unwrap();
            for (number, line) in text.lines().enumerate() {
                for reader in readers {
                    assert!(!line.contains(reader) || line.trim_start().starts_with("direct:"), "{file}:{}: {reader} on the window's thread", number + 1);
                }
            }
        }
        let backend = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/backend.rs")).unwrap();
        for kind in ["_ if kind.starts_with(\"settings-\")", "\"accounts\" =>", "\"devices\" =>", "\"share-status\" =>", "\"share-candidates\" =>", "\"reaches-view\" =>", "\"app-notes-setup\" =>", "\"agendas-setup\" =>"] {
            assert!(backend.contains(kind), "`ask` makes {kind}");
        }
    }

    /// The Texts page reads the phones' logs off the window's thread: they
    /// are read and opened whole, megabytes each, and the page asked them at
    /// every start, made with the window (perf, 16 December 2026: 19 MB read
    /// on the window's thread in the first seconds).
    #[test]
    fn the_texts_page_is_made_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let page = std::fs::read_to_string(dir.join("qml/TextsPage.qml")).unwrap();
        for synchronous in ["texts(\"view\"", "texts(\"conversation\""] {
            assert!(!page.contains(synchronous), "TextsPage.qml asks {synchronous} on the window's thread");
        }
        // What it writes or opens goes to the acts' worker (`actOff` "texts").
        for verb in ["send", "send-mms", "again", "archive", "delete", "draft-use", "draft-discard", "media", "save-media", "close"] {
            assert!(!page.contains(&format!("page.act(\"{verb}\"")), "TextsPage.qml makes {verb} on the window's thread");
        }
        assert!(page.contains("ask(\"texts-view\"") && page.contains("ask(\"texts-conversation\""), "asked through `ask`");
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        assert!(backend.contains("\"texts-view\" | \"texts-conversation\" =>"), "`ask` makes both");
    }

    /// Accounts counts each account's lines of "did not reach its server" off
    /// the window's thread: each card asked the whole log there, each line made
    /// whole and its targets read from every calendar (perf, 16 December 2026:
    /// some 10 000 `stat`s on the window's thread as the page showed).
    #[test]
    fn accounts_count_what_did_not_reach_its_server_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let page = std::fs::read_to_string(dir.join("qml/AccountsPage.qml")).unwrap();
        assert!(!page.contains("sioul.refusedLog("), "AccountsPage.qml reads the log on the window's thread");
        assert!(page.contains("kind: \"refused-counts\""), "asked through `ask`");
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        assert!(backend.contains("\"refused-counts\" => Arc::new(crate::refused::counts_json)"), "`ask` makes it");
    }

    /// The configuration's migrations run off the window's thread at start,
    /// before the views' jobs, which start at their end (before: four reads
    /// of the whole configuration, two under its exclusive lock, on the
    /// window's thread before the first frame).
    #[test]
    fn the_configuration_is_migrated_off_the_window_s_thread_before_the_jobs() {
        let backend = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/backend.rs")).unwrap();
        let start = backend.find("    fn start(mut self: Pin<&mut Self>) {").unwrap();
        let body = &backend[start..start + backend[start..].find("\n    }\n").unwrap()];
        assert!(!body.contains("config::migrate_") && !body.contains("mirrors::migrate_at_start"), "a migration on the window's thread");
        let spawned = body.find("crate::spawn_named(\"backend\", move || {\n                // The settings the last run").expect("the migrations on a thread of their own");
        let migrated = body[spawned..].find("\n                migrate_at_start();").expect("the migrations on that thread");
        let jobs = body[spawned..].find("start_jobs(&later, &held)").expect("the jobs started at their end");
        assert!(jobs > migrated);
        assert_eq!(body.matches("start_jobs(").count(), 1, "the jobs started once, after the migrations");
    }

    /// Regression (15am, 29 December 2026): a timer left running at an update
    /// or a restart is shown by the window's start, on a thread of its own,
    /// never only by the first plan or the minute's turn (which waits 30 s).
    #[test]
    fn a_timer_left_running_is_shown_at_the_window_s_start() {
        let backend = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/backend.rs")).unwrap();
        let start = backend.find("    fn start(mut self: Pin<&mut Self>) {").unwrap();
        let body = &backend[start..start + backend[start..].find("\n    }\n").unwrap()];
        assert!(body.contains("crate::spawn_named(\"time-note\", move || crate::work::focus_said(&qt, &shared));"), "off the window's thread, at the start");
    }

    /// A budget's detail is made off the window's thread, from the
    /// configuration alone (perf, 16 December 2026: each budget opened read
    /// the whole world there, every senders' list and address book).
    #[test]
    fn a_budget_s_detail_is_made_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let detail = std::fs::read_to_string(dir.join("qml/BudgetDetail.qml")).unwrap();
        assert!(detail.contains("sioul.ask(\"budget-detail\""), "asked through `ask`");
        assert_eq!(detail.matches("sioul.budgetDetail(").count(), 1, "the direct call for stand-ins alone");
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        assert!(backend.contains("\"budget-detail\" => {"), "`ask` makes it");
        let made = backend.find("pub(crate) fn budget_detail_view(").unwrap();
        let body = &backend[made..made + backend[made..].find("\n}\n").unwrap()];
        assert!(!body.contains("World::load"), "the configuration alone");
    }

    /// Accounts lists your accounts from the configuration alone, before the
    /// Porch has read any mail (issue #6: "No account yet" while three synced).
    #[test]
    fn accounts_are_listed_from_the_configuration_alone() {
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("accounts-view-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let path = base.join("config.toml");
        let config = "[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"jane@example.net\"\nhost = \"imap.example.net\"\n\n[[account]]\nid = \"calendars\"\nkind = \"dav\"\naddress = \"jane@example.net\"\nhost = \"dav.example.net\"\n";
        std::fs::write(&path, config).unwrap();
        TEST_CONFIG.with(|own| *own.borrow_mut() = Some(path));
        let listed: Vec<serde_json::Value> = serde_json::from_str(&accounts_view(&Shared::default())).unwrap();
        TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(listed.len(), 3, "{listed:?}");
    }

    /// What held the window on a slow computer with a sealed profile (the
    /// Windows hang of 8 December 2026): the Projects page is made off the
    /// window's thread, and asks no store from QML any more.
    #[test]
    fn the_projects_page_is_made_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let projects = std::fs::read_to_string(dir.join("src/projects.rs")).unwrap();
        let start = projects.find("pub(crate) fn show_page(").unwrap();
        let coalesced = projects[start..].find("coalesced(").unwrap();
        let made = projects[start..].find("page_view(").unwrap();
        assert!(coalesced < made, "the Projects page made on its job's thread");
        let page = std::fs::read_to_string(dir.join("qml/ProjectsPage.qml")).unwrap();
        for synchronous in ["sioul.projectsPage(", "sioul.projectPage(", "sioul.clientProfile(", "sioul.settings("] {
            assert!(!page.contains(synchronous), "ProjectsPage.qml asks {synchronous} on the window's thread");
        }
    }

    /// A client's profile is read off the window's thread wherever the window shows or opens
    /// it (review 59 R59-6): Contacts' profile line, at each card opened and after each write of
    /// a client (`client-profile`), and « Ajouter ▸ Client » (`client-open`, a kind of its own:
    /// review 61 R61-2, `asked::tests::two_askers_of_a_client_s_profile_are_both_answered`) ask
    /// it; no page calls a synchronous reader of it, and the window has none left to call.
    #[test]
    fn a_client_s_profile_is_asked_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        assert!(!backend.contains(&["fn client_profile(self", ": &Sioul"].concat()), "no synchronous invokable");
        assert!(backend.contains("\"client-profile\" | \"client-open\" => {"), "both kinds asked of the one reader");
        for (name, needs) in [("qml/ContactBlock.qml", "kind: \"client-profile\""), ("qml/ContactsPage.qml", ""), ("qml/main.qml", "askSaid(\"client-open\"")] {
            let page = std::fs::read_to_string(dir.join(name)).unwrap();
            assert!(!page.contains("sioul.clientProfile("), "{name} reads a client's profile on the window's thread");
            assert!(page.contains(needs), "{name} asks it: {needs}");
        }
        // The store's clients listed once for it, never a second time for the card's id.
        let invoices = std::fs::read_to_string(dir.join("src/invoices.rs")).unwrap();
        let body = invoices.split("pub(crate) fn client_profile(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert_eq!((body.matches("record::list(").count(), body.matches("card_id_of_profile(").count(), body.matches("clients_now()").count()), (1, 0, 0), "{body}");
    }

    /// A contact card's « How they reach you » and where they live are asked off the window's
    /// thread (implementer 66's note: ContactBlock read both there): the synchronous `person_of`
    /// invokable is gone; each kind is made by its reader on the kind's own thread; ContactBlock
    /// asks both by an `Asked` of its own and calls no synchronous reader.
    #[test]
    fn a_contact_s_list_and_place_are_asked_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        assert!(!code.contains(&["fn person_of(self", ": &Sioul"].concat()) && !code.contains(&["fn person_of(&self", ", key: &QString)"].concat()), "no synchronous invokable");
        for (kind, reader) in [("contact-mail", "crate::senders::person_json(&key)"), ("contact-place", "crate::map::first_placed(&shared, &geo, &addresses)")] {
            let arm = code.split(&format!("\"{kind}\" => {{")).nth(1).unwrap_or_else(|| panic!("{kind} is asked")).split("\n            }\n").next().unwrap();
            assert!(arm.contains(&format!("Arc::new(move || {reader})")), "{kind}: {arm}");
        }
        let block = std::fs::read_to_string(dir.join("qml/ContactBlock.qml")).unwrap();
        for (kind, name) in [("contact-mail", "mailAsk"), ("contact-place", "placeAsk")] {
            let asker = block.split(&format!("readonly property Asked {name}: Asked {{")).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n    }\n").next().unwrap();
            assert!(asker.contains(&format!("kind: \"{kind}\"")), "{name}: {asker}");
        }
        assert!(!block.contains("sioul.personOf(") && !block.contains("sioul.placeOf("), "nothing read on the window's thread");
        // « Remove… » asks nothing first any more: the household's « Delete » is the card's own.
        assert!(!code.contains("\"person-removal\" =>") && !dir.join("qml/RemovePersonDialog.qml").exists(), "no removal's question left");
    }

    /// A contact card's « Facturer » makes its draft on the forms' thread and opens it on the
    /// answer (`make_invoice_draft` → `invoice_draft_made`), and its hours' forms take the hours
    /// their section shows: ContactBlock reads and writes nothing on the window's thread (review
    /// 66 R66-7).
    #[test]
    fn a_contact_s_bill_and_hours_are_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        assert!(code.contains("fn make_invoice_draft(self: &Sioul, token: &QString, making: &QString);") && code.contains("fn invoice_draft_made(self: Pin<&mut Sioul>, token: QString, answer: QString);"));
        let made = code.split("    fn make_invoice_draft(&self, token: &QString, making: &QString) {").nth(1).expect("its body").split("\n    }\n").next().unwrap();
        assert!(made.contains("shared.form_writes.clone()") && made.contains("queue.put(") && made.contains("crate::invoices::new_draft(&shared, &making)") && made.contains("invoice_draft_made("), "{made}");
        // Answered when the making breaks too: the button is never left greyed (review 68 R68-N7).
        assert!(made.contains("std::panic::catch_unwind(") && made.contains("\"error\": tr().text(\"task-save-failed-unknown\""), "{made}");
        let block = std::fs::read_to_string(dir.join("qml/ContactBlock.qml")).unwrap();
        assert!(!block.contains("sioul.newInvoiceDraft(") && !block.contains("sioul.contactHours("), "nothing read or written on the window's thread");
        assert!(block.contains("block.sioul.makeInvoiceDraft(block.billAsked,") && block.contains("function onInvoiceDraftMade(token, answer) {"));
    }

    /// An office's hours on its card are asked (`contact-hours`, `offices::contact_hours`) at open,
    /// at each change of the contacts and each minute: the synchronous invokable is gone, and
    /// OpeningHours.qml reads nothing on the window's thread (implementer 68's note).
    #[test]
    fn an_office_s_hours_are_asked_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        assert!(!code.contains(&["fn contact_hours(", "self: &Sioul"].concat()) && !code.contains(&["fn contact_hours(", "&self"].concat()), "no synchronous invokable");
        let arm = code.split("\"contact-hours\" => {").nth(1).expect("contact-hours is asked").split("\n            }\n").next().unwrap();
        assert!(arm.contains("crate::offices::contact_hours(&key)") && arm.contains("\"null\""), "{arm}");
        let section = std::fs::read_to_string(dir.join("qml/OpeningHours.qml")).unwrap();
        assert!(section.contains("kind: \"contact-hours\"") && !section.contains("sioul.contactHours("), "the section asks it");
    }

    /// An office's hours' acts on its card (« Rappeler… », « C'est un bureau… », a pick of hours,
    /// a number or an address added) are made by the forms' thread (`hours_act` →
    /// `offices::act`, told by `thing_written` with their token): the synchronous invokables are
    /// gone, no page calls them, `call_back`'s second press within a second is kept by `Shared`,
    /// never a static (implementer 81, the window's thread).
    #[test]
    fn an_office_s_hours_acts_are_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        // The hours typed in its form too (implementer 83): `save_contact_hours` is an act.
        assert!(std::fs::read_to_string(dir.join("src/offices.rs")).unwrap().contains("\"save\" => save_contact_hours(qt, shared, &key, &asked[\"typed\"].to_string()),"));
        let form = std::fs::read_to_string(dir.join("qml/OpeningHoursForm.qml")).unwrap();
        assert!(!form.contains(".saveContactHours(") && form.contains("form.sioul.hoursAct(form.saving, \"save\","), "the form saves through the act");
        for gone in ["fn mark_office(self", "fn call_back(self", "fn pick_hours(", "fn add_to_card(self", "fn save_contact_hours(self"] {
            assert!(!code.contains(gone), "a synchronous door left: {gone}");
        }
        assert!(code.contains("fn hours_act(self: &Sioul, token: &QString, act: &QString, json: &QString);"));
        let act = code.split("    fn hours_act(&self, token: &QString, act: &QString, json: &QString) {").nth(1).expect("its body").split("\n    }\n").next().unwrap();
        assert!(act.contains("shared.form_writes.clone()") && act.contains("queue.put(") && act.contains("std::panic::catch_unwind(") && act.contains("crate::offices::act(&qt, &shared, &act, &json)") && act.contains("thing_written("), "{act}");
        let offices = std::fs::read_to_string(dir.join("src/offices.rs")).unwrap();
        let offices = offices.split("#[cfg(test)]").next().unwrap();
        // A declaration, never the word: `&'static str` is no static (review 81 R81-3).
        let declared = |l: &str| {
            let l = l.trim_start();
            ["static ", "pub static ", "pub(crate) static ", "pub(super) static "].iter().any(|d| l.starts_with(d)) || l.starts_with("thread_local!")
        };
        assert!(!offices.lines().any(declared), "no static in offices.rs");
        assert!(declared("    static LAST_CALL_BACK: Mutex<u8> = Mutex::new(0);") && !declared("fn map_stopped() -> &'static str {"), "a declaration is told from a lifetime");
        let dispatch = offices.split("pub(crate) fn act(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for arm in ["\"mark\" => mark_office(", "\"call-back\" => call_back(", "\"pick\" => pick(", "\"add\" => add_to_card("] {
            assert!(dispatch.contains(arm), "{arm}");
        }
        for folder in ["qml", "qml/android"] {
            for entry in std::fs::read_dir(dir.join(folder)).unwrap().flatten() {
                if entry.path().extension().is_some_and(|e| e == "qml") {
                    let text = std::fs::read_to_string(entry.path()).unwrap();
                    for door in [".markOffice(", ".callBack(", ".pickHours(", ".addToCard("] {
                        assert!(!text.contains(&format!("sioul{door}")), "{} calls {door}", entry.path().display());
                    }
                }
            }
        }
        for (page, calls) in [("qml/OpeningHours.qml", ["hours.sioul.hoursAct(token, name,"].as_slice()), ("qml/OpeningHoursLookup.qml", ["lookup.sioul.hoursAct(lookup.picking, \"pick\",", "lookup.sioul.hoursAct(token, \"add\","].as_slice())] {
            let text = std::fs::read_to_string(dir.join(page)).unwrap();
            for call in calls {
                assert!(text.contains(call) && text.contains("function onThingWritten(token, answer) {"), "{page} asks {call} and hears its answer");
            }
        }
        let main = std::fs::read_to_string(dir.join("qml/main.qml")).unwrap();
        assert!(main.contains("sioul.hoursAct(\"demo-mark\", \"mark\", JSON.stringify({ key: contactsPage.openKey }))"));
    }

    /// A supply's stock, lots, planned tasks and history are its side card's block (SupplyBlock.qml,
    /// card-unity step 14), read off the window's thread (`ask("supply-card")` → `supplies::card`);
    /// its acts and the Stocks page's code read are made by the forms' thread (`supply_act` →
    /// `supplies::act`, told by `thing_written` with their token): the synchronous doors are
    /// gone, no page calls them, and the old supply dialog is gone with them.
    #[test]
    fn a_supply_s_block_reads_and_acts_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        for gone in ["fn supply_card(self", "fn save_supply(self", "fn supply_moved(self", "fn supply_item_changed(self", "fn supply_item_added(self", "fn supply_item_counted(self", "fn supply_code_read(self", "fn supply_compare(self", "fn supply_field(self"] {
            assert!(!code.contains(gone), "a synchronous door left: {gone}");
        }
        assert!(code.contains("fn supply_act(self: &Sioul, token: &QString, act: &QString, json: &QString);"));
        let act = code.split("    fn supply_act(&self, token: &QString, act: &QString, json: &QString) {").nth(1).expect("its body").split("\n    }\n").next().unwrap();
        assert!(act.contains("shared.form_writes.clone()") && act.contains("queue.put(") && act.contains("std::panic::catch_unwind(") && act.contains("crate::supplies::act(&qt, &shared, &act, &json)") && act.contains("thing_written("), "{act}");
        let arm = code.split("\"supply-card\" => {").nth(1).expect("supply-card is asked").split("\n            }\n").next().unwrap();
        assert!(arm.contains("crate::supplies::card(&shared, &id)"), "{arm}");
        let supplies = std::fs::read_to_string(dir.join("src/supplies.rs")).unwrap();
        let dispatch = supplies.split("pub(crate) fn act(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for arm in ["\"received\" => ", "\"count\" => ", "\"arrived\" => ", "\"lot\" => ", "\"lot-count\" => ", "\"save\" => ", "\"field\" => ", "other => read_act(other, &asked)"] {
            assert!(dispatch.contains(arm), "{arm}");
        }
        assert!(!dir.join("qml/SupplyCard.qml").exists(), "the old supply dialog is gone");
        for folder in ["qml", "qml/android"] {
            for entry in std::fs::read_dir(dir.join(folder)).unwrap().flatten() {
                if entry.path().extension().is_some_and(|e| e == "qml") {
                    let text = std::fs::read_to_string(entry.path()).unwrap();
                    for door in [".supplyCard(", ".saveSupply(", ".supplyMoved(", ".supplyItemChanged(", ".supplyItemAdded(", ".supplyItemCounted(", ".supplyCodeRead(", ".supplyCompare(", ".supplyField(", "SupplyCard {"] {
                        assert!(!text.contains(door), "{} calls {door}", entry.path().display());
                    }
                }
            }
        }
        let block = std::fs::read_to_string(dir.join("qml/SupplyBlock.qml")).unwrap();
        assert!(block.contains("kind: \"supply-card\"") && block.contains("block.sioul.supplyAct(token, name,") && block.contains("function onThingWritten(token, answer) {"), "the block asks and acts");
        let page = std::fs::read_to_string(dir.join("qml/SuppliesPage.qml")).unwrap();
        assert!(page.contains("page.sioul.supplyAct(token, \"code-read\",") && page.contains("function onThingWritten(token, answer) {"), "the page's code read is an act");
    }

    /// A date asked's card is read off the window's thread (`ask("dated-card")` → `dated::card`)
    /// and its acts (a letter's task, its appointment, Done; a paper's renewal; an invoice paid;
    /// a prescription fetched), and the Projects page's « Payée », are made by the forms' thread
    /// (`dated_act` → `dated::act`, told by `thing_written` with their token): `set_invoice_paid`
    /// is gone, DatedCard.qml and ProjectsPage.qml call no synchronous door (implementer 83, the
    /// window's thread). LettersSection, PorchPage, PapersPage, HealthPage and main.qml's demo
    /// steps act through `dated_act` too, and main.qml opens a dated card on its `dated-open`
    /// answer (implementer 89; a kind of its own, review 89 R89-1): the synchronous doors are gone.
    /// The official calendars a subscription offers are asked the same way (`subscribe-officials`).
    #[test]
    fn a_date_asked_s_card_reads_and_acts_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        for door in ["fn set_invoice_paid(", "fn dated_card(", "fn letter_task(", "fn letter_event(", "fn letter_done(", "fn plan_renewal(", "fn refilled("] {
            assert!(!code.contains(door), "a synchronous door left: {door}");
        }
        assert!(code.contains("fn dated_act(self: &Sioul, token: &QString, act: &QString, json: &QString);"));
        let act = code.split("    fn dated_act(&self, token: &QString, act: &QString, json: &QString) {").nth(1).expect("its body").split("\n    }\n").next().unwrap();
        for part in ["shared.form_writes.clone()", "queue.put(", "std::panic::catch_unwind(", "crate::dated::act(&qt, &shared, &act, &json)", "thing_written("] {
            assert!(act.contains(part), "{part}: {act}");
        }
        let arm = code.split("\"dated-card\" | \"dated-open\" => {").nth(1).expect("dated-card is asked").split("\n            }\n").next().unwrap();
        assert!(arm.contains("crate::dated::card(&shared, &dated, &key)"), "{arm}");
        let dated = std::fs::read_to_string(dir.join("src/dated.rs")).unwrap();
        let acts = dated.split("pub(crate) fn act(").nth(1).expect("dated::act").split("\n}\n").next().unwrap();
        for part in [
            "\"letter-task\" => (text(\"id\"), crate::letters::make_task(qt, shared, &text(\"id\")))",
            "\"letter-event\" => (text(\"id\"), crate::letters::make_event(qt, shared, &text(\"id\")))",
            "\"letter-done\" => (text(\"id\"), crate::letters::done(qt, shared, &text(\"id\"), &text(\"project\")))",
            "\"plan-renewal\" => (text(\"id\"), crate::papers::plan_renewal(qt, shared, &text(\"id\")))",
            "crate::projects::set_paid(qt, shared, &text(\"number\"), asked[\"paid\"].as_bool().unwrap_or(true))",
            "\"refilled\" => (text(\"id\"), crate::health::refilled(&shared.hours, &text(\"id\")))",
        ] {
            assert!(acts.contains(part), "{part}: {acts}");
        }
        for file in ["DatedCard.qml", "DatedOpener.qml", "LettersSection.qml", "PorchPage.qml", "PapersPage.qml", "HealthPage.qml", "main.qml"] {
            let text = std::fs::read_to_string(dir.join("qml").join(file)).unwrap();
            for door in ["sioul.datedCard(", "sioul.letterTask(", "sioul.letterEvent(", "sioul.letterDone(", "sioul.planRenewal(", "sioul.setInvoicePaid(", "sioul.refilled("] {
                assert!(!text.contains(door), "{file} calls {door}");
            }
        }
        let card = std::fs::read_to_string(dir.join("qml/DatedCard.qml")).unwrap();
        assert!(card.contains("kind: \"dated-card\"") && card.contains("card.sioul.datedAct(token, act, JSON.stringify(args))"), "the card asks and acts");
        let main = std::fs::read_to_string(dir.join("qml/main.qml")).unwrap();
        // The opening has a kind of its own (DatedOpener.qml, tst_datedopener.qml): asked.rs keeps
        // one job per kind, so an open card's re-read (`dated-card`) would drop it (review 89 R89-1).
        let opener = std::fs::read_to_string(dir.join("qml/DatedOpener.qml")).unwrap();
        assert!(!opener.contains("askSaid(\"dated-card\"") && opener.contains("opener.sioul.askSaid(\"dated-open\", args)") && opener.contains("asked: \"dated-open \" + args"), "the opening asks its own kind");
        assert!(!main.contains("askSaid(\"dated-card\"") && main.contains("return datedOpener.open(item, fromCard)") && main.contains("function onAnswered(key, answer) {\n            datedOpener.heard(key, answer)"), "a dated card opens on its answer");
        for (file, act) in [("LettersSection.qml", "section.sioul.datedAct(token, act, JSON.stringify(args))"), ("PorchPage.qml", "page.sioul.datedAct(token, act,"), ("PapersPage.qml", "page.sioul.datedAct(token, \"plan-renewal\""), ("HealthPage.qml", "page.sioul.datedAct(token, \"refilled\"")] {
            assert!(std::fs::read_to_string(dir.join("qml").join(file)).unwrap().contains(act), "{file} acts through datedAct");
        }
        let projects = std::fs::read_to_string(dir.join("qml/ProjectsPage.qml")).unwrap();
        assert!(!projects.contains(".setInvoicePaid(") && projects.contains("page.sioul.datedAct(token, \"invoice-paid\""), "the Projects page's « Payée »");
        // The official calendars a subscription offers, asked too (`subscribe-officials`).
        assert!(!code.contains("fn subscribe_officials(") && code.contains("\"subscribe-officials\" => Arc::new(crate::subscriptions::officials),"));
        let form = std::fs::read_to_string(dir.join("qml/SubscribeForm.qml")).unwrap();
        assert!(!form.contains(".subscribeOfficials(") && form.contains("kind: \"subscribe-officials\""), "the subscription's form asks its offer");
    }

    /// An agenda made (« Nouvel agenda… », a new task list) or subscribed to from its form is
    /// made by the forms' thread (`agenda_act` → `servers::make`, `subscriptions::subscribe`,
    /// told by `thing_written` with its token): the synchronous invokables are gone, no page calls
    /// them, each form asks with a token and hears its own answer (implementer 81).
    #[test]
    fn an_agenda_made_or_subscribed_is_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        for gone in ["fn new_agenda(", "fn subscribe_calendar("] {
            assert!(!code.contains(gone), "a synchronous door left: {gone}");
        }
        assert!(code.contains("fn agenda_act(self: &Sioul, token: &QString, act: &QString, json: &QString);"));
        let act = code.split("    fn agenda_act(&self, token: &QString, act: &QString, json: &QString) {").nth(1).expect("its body").split("\n    }\n").next().unwrap();
        for part in ["shared.form_writes.clone()", "queue.put(", "std::panic::catch_unwind(", "\"new\" => match crate::servers::make(&qt, &shared, &json)", "\"subscribe\" => serde_json::from_str::<serde_json::Value>(&crate::subscriptions::subscribe(&qt, &shared, &json))", "thing_written("] {
            assert!(act.contains(part), "{part}: {act}");
        }
        for folder in ["qml", "qml/android"] {
            for entry in std::fs::read_dir(dir.join(folder)).unwrap().flatten() {
                if entry.path().extension().is_some_and(|e| e == "qml") {
                    let text = std::fs::read_to_string(entry.path()).unwrap();
                    assert!(!text.contains(".newAgenda(") && !text.contains(".subscribeCalendar("), "{} calls a synchronous door", entry.path().display());
                }
            }
        }
        for (page, call) in [("qml/NewAgendaForm.qml", "form.sioul.agendaAct(form.making, \"new\","), ("qml/SubscribeForm.qml", "form.sioul.agendaAct(form.making, \"subscribe\",")] {
            let text = std::fs::read_to_string(dir.join(page)).unwrap();
            assert!(text.contains(call) && text.contains("token === form.making"), "{page} asks and hears its own answer");
        }
    }

    /// Every new invoice draft is made by the forms' thread (`make_invoice_draft`, told by
    /// `invoice_draft_made`): « Nouveau ▸ Facture »'s two paths, Invoices' New and Deposit
    /// invoice… as the contact card's « Facturer »; the synchronous maker is gone and no page
    /// calls it (implementer 68's note).
    #[test]
    fn every_invoice_draft_is_made_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        assert!(!code.contains(&["fn new_invoice_draft(", "self"].concat()), "no synchronous maker");
        for entry in std::fs::read_dir(dir.join("qml")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "qml") {
                assert!(!std::fs::read_to_string(&path).unwrap().contains(".newInvoiceDraft("), "{}", path.display());
            }
        }
        let main = std::fs::read_to_string(dir.join("qml/main.qml")).unwrap();
        assert_eq!(main.matches("window.makeInvoiceDraft({ client: ").count(), 2, "« Nouveau ▸ Facture »'s two paths");
        let heard = main.split("    function invoiceDraftHeard(token, answer) {").nth(1).expect("its answer").split("\n    }\n").next().unwrap();
        assert!(heard.contains("token !== window.invoiceAsked") && heard.contains("window.openInvoiceDraft(draft.draft)"), "{heard}");
        assert!(main.contains("function onInvoiceDraftMade(token, answer) {\n            window.invoiceDraftHeard(token, answer)"));
        let tab = std::fs::read_to_string(dir.join("qml/InvoicesTab.qml")).unwrap();
        assert!(tab.contains("tab.sioul.makeInvoiceDraft(tab.newAsked, \"{}\")"));
        let deposit = std::fs::read_to_string(dir.join("qml/InvoiceDepositDialog.qml")).unwrap();
        assert!(deposit.contains("dialog.sioul.makeInvoiceDraft(dialog.asked, JSON.stringify(making))"));
    }

    /// The persons' doors review 63 R63-10 named are acts of `person_act` (`persons::act_off`):
    /// their synchronous invokables are gone, no page calls them, and each caller asks with a
    /// token and hears its own answer.
    #[test]
    fn the_household_s_other_doors_are_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        let persons = std::fs::read_to_string(dir.join("src/persons.rs")).unwrap();
        let now = persons.split("\nfn act_now(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let doors = [
            ("fn set_letter_for(", "sioul.setLetterFor(", "\"letter-for\" =>"),
            ("fn make_person_of(", "sioul.makePersonOf(", "\"make-person-of\" =>"),
            ("fn set_agenda_person(", "sioul.setAgendaPerson(", "\"agenda-person\" =>"),
            ("fn end_person(", "sioul.endPerson(", "\"end\" =>"),
            ("fn person_keeps(", "sioul.personKeeps(", "\"keeps\" =>"),
        ];
        // The Porch's card of the persons made: asked, and its « said » written off the window's thread.
        assert!(!code.contains(&["fn persons_made(", "self: &Sioul"].concat()) && !code.contains(&["fn persons_made(", "&self"].concat()), "no synchronous reader");
        assert!(code.contains("\"persons-made\" => Arc::new(crate::persons::made_card),"));
        let said = code.split("    fn persons_made_said(&self) {").nth(1).expect("its body").split("\n    }\n").next().unwrap();
        assert!(said.contains("form_writes.put(") && said.contains("crate::persons::made_said"), "{said}");
        let porch = std::fs::read_to_string(dir.join("qml/PorchPage.qml")).unwrap();
        assert!(porch.contains("kind: \"persons-made\"") && !porch.contains("sioul.personsMade("), "the Porch asks it");
        for (gone, door, act) in doors {
            assert!(!code.contains(gone), "a synchronous door left: {gone}");
            assert!(now.contains(act), "{act}");
            for folder in ["qml", "qml/android"] {
                for entry in std::fs::read_dir(dir.join(folder)).unwrap().flatten() {
                    if entry.path().extension().is_some_and(|e| e == "qml") {
                        assert!(!std::fs::read_to_string(entry.path()).unwrap().contains(door), "{} calls {door}", entry.path().display());
                    }
                }
            }
        }
        // The household's « Delete » is the card's own (`things::remove`, record-only, with « Annuler »):
        // no act of its own, no removal of its own nor its Undo (the owner's decision of 28 December 2026).
        let household = std::fs::read_to_string(dir.join("qml/Household.qml")).unwrap();
        assert!(household.contains("household.sioul.removeThing(") && !household.contains("\"remove\"") && !household.contains("\"undo-remove\""));
        assert!(!now.contains("\"remove\" =>") && !now.contains("\"undo-remove\" =>"), "the acts are gone");
        for (page, call, check) in [
            ("LettersSection.qml", "section.sioul.personAct(section.forAsked, \"letter-for\",", "token !== section.forAsked"),
            ("DatedCard.qml", "card.sioul.personAct(token, \"make-person-of\",", "hasOwnProperty.call(card.personPending, token)"),
            ("AgendasSetup.qml", "setup.sioul.personAct(setup.personAsked, \"agenda-person\",", "token !== setup.personAsked"),
            ("ContactsPage.qml", "page.sioul.personAct(page.keepsAsked, \"keeps\",", "token !== page.keepsAsked"),
            ("ContactsPage.qml", "page.sioul.personAct(token, \"end\",", "hasOwnProperty.call(ending.pending, token)"),
        ] {
            let text = std::fs::read_to_string(dir.join("qml").join(page)).unwrap();
            assert!(text.contains(call) && text.contains(check), "{page} asks and hears its own answer");
        }
        // An agenda's person written: its name shown everywhere again, from the forms' thread.
        let act = code.split("    fn person_act(&self, token: &QString, act: &QString, json: &QString) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(act.contains("if written && agenda {\n                pim::show_pim(&qt, &shared);\n                work::show_work(&qt, &shared);"), "{act}");
    }

    /// A person's page and the household act off the window's thread (implementer 62's « Not
    /// done »: a card linked or taken off, « Same as… », « This is not a person » and the
    /// hand-over line locked, read and wrote the persons, the ties and the agendas' settings
    /// there; the cards offered to link read every address book there): the five synchronous
    /// invokables are gone, `person_act` only queues the act on the forms' thread, the cards
    /// offered are asked (`person-card-choices`), and no page calls the old doors.
    #[test]
    fn a_person_s_page_acts_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        for gone in ["fn link_person_card(", "fn person_card_choices(", "fn same_person(", "fn person_handover_said(", "fn not_a_person(self"] {
            assert!(!code.contains(gone), "a synchronous door left: {gone}");
        }
        let act = code.split("    fn person_act(&self, token: &QString, act: &QString, json: &QString) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(act.contains("crate::persons::act_off(&self.shared().form_writes,") && act.contains("thing_written("), "{act}");
        // The persons said changed only when the act wrote (review 63 R63-3).
        assert!(act.contains("if written {\n                    sioul.as_mut().persons_changed();") && act.contains("a[\"problem\"].as_str().is_none_or(str::is_empty)"), "{act}");
        // The store's writer spelt in parts, so that the guard over tests writing the persons
        // does not take this test for one (review 63 R63-1).
        let change = ["persons", "::change("].concat();
        for writer in ["link_card(", "not_a_person(", "same_as(", "handover_said(", change.as_str()] {
            assert!(!act.contains(writer), "{writer} on the window's thread: {act}");
        }
        let choices = code.split("\"person-card-choices\" => {").nth(1).unwrap().split("\n            }\n").next().unwrap();
        assert!(choices.contains("Arc::new(move || crate::persons::card_choices(&query))"), "{choices}");
        let persons = std::fs::read_to_string(dir.join("src/persons.rs")).unwrap();
        let off = persons.split("pub(crate) fn act_off(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(off.contains("queue.put(") && off.find("queue.put(").unwrap() < off.find("act_now(").unwrap() && off.contains("tell(token,"), "{off}");
        let mut pages = Vec::new();
        for folder in ["qml", "qml/android"] {
            for entry in std::fs::read_dir(dir.join(folder)).unwrap().flatten() {
                if entry.path().extension().is_some_and(|e| e == "qml") {
                    pages.push((entry.path().display().to_string(), std::fs::read_to_string(entry.path()).unwrap()));
                }
            }
        }
        for (name, page) in &pages {
            for door in ["sioul.linkPersonCard(", "sioul.personCardChoices(", "sioul.samePerson(", "sioul.personHandoverSaid(", "sioul.notAPerson("] {
                assert!(!page.contains(door), "{name} calls {door}");
            }
        }
        let block = std::fs::read_to_string(dir.join("qml/PersonBlock.qml")).unwrap();
        assert!(block.contains("kind: \"person-card-choices\"") && block.contains("sioul.personAct("), "the block asks");
        assert!(act.contains("persons_changed()"), "the household told once the act is made");
    }

    /// A person written on their card reads the household and the card's person once each, off
    /// the window's thread (review 62 R62-7: three `household()` and a `personOfCard` there for
    /// each field): « Proches » asks it on `personsChanged` alone, Contacts asks the card's person,
    /// neither reads it again for a person written nor for the person's page changed.
    #[test]
    fn a_person_written_reads_the_household_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let code = backend.split("\nmod tests {").next().unwrap();
        assert!(!code.contains("fn person_of_card("), "no synchronous reader of a card's person");
        assert!(code.contains("Arc::new(move || crate::persons::household(&crate::mail::hidden_later(&shared)))") && code.contains("Arc::new(move || crate::persons::of_card(&uid))"), "both asked");
        let household = std::fs::read_to_string(dir.join("qml/Household.qml")).unwrap();
        assert!(!household.contains("sioul.household(") && household.contains("kind: \"household\""), "« Proches » asks");
        let contacts = std::fs::read_to_string(dir.join("qml/ContactsPage.qml")).unwrap();
        assert!(!contacts.contains("sioul.personOfCard(") && !contacts.contains("sioul.household("), "Contacts reads neither on the window's thread");
        // The contact's card (ContactBlock.qml, card-unity step 13e) asks the person it is and the
        // household; a person written asks the card's person again, never the household.
        let block = std::fs::read_to_string(dir.join("qml/ContactBlock.qml")).unwrap();
        assert!(!block.contains("sioul.personOfCard(") && !block.contains("sioul.household(") && block.contains("kind: \"person-of-card\"") && block.contains("kind: \"household\""), "the card asks both");
        let changed = block.split("    function heard(token, answer) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(!changed.contains("householdAsk") && changed.contains("block.personAsk.againSaid()"), "{changed}");
        let page = contacts.split("PersonPage {").nth(1).unwrap().split("\n                }\n").next().unwrap();
        assert!(!page.contains("household.reload()"), "{page}");
    }

    /// A message opened reads no address book on the window's thread: its
    /// sender's contact is found with the message, off it (8 December 2026).
    #[test]
    fn a_sender_s_contact_is_found_off_the_window_s_thread() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let backend = std::fs::read_to_string(dir.join("src/backend.rs")).unwrap();
        let start = backend.find("fn read_message(self: Pin<&mut Self>").unwrap();
        let body = &backend[start..start + backend[start..].find("\n    }\n").unwrap()];
        // A thread of its own, named (perf-idle) or not, which reads the message (`read_now`).
        let spawned = ["std::thread::spawn", "spawn_named("].iter().filter_map(|t| body.find(t)).min().unwrap();
        assert!(spawned < body.find("read_now(").unwrap(), "the message read off the window's thread");
        let now = backend.find("pub(crate) fn read_now(").unwrap();
        let now_body = &backend[now..now + backend[now..].find("\n}\n").unwrap()];
        assert!(now_body.contains("with_sender_contact("), "the sender's contact found with the message");
        let reader = std::fs::read_to_string(dir.join("qml/Reader.qml")).unwrap();
        let read = reader.find("function onMessageRead(").unwrap();
        let end = read + reader[read..].find("\n        }\n").unwrap();
        assert!(!reader[read..end].contains("contactFor("), "no address book read as a message opens");
        assert_eq!(with_sender_contact("not a message".into()), "not a message");
        let none: serde_json::Value = serde_json::from_str(&with_sender_contact(r#"{"subject":"Hi"}"#.into())).unwrap();
        assert_eq!(none["sender_contact"], "", "no sender, no contact");
    }

    /// A mail report with nothing new leaves the views as they are while the
    /// address's Maildir stays as its last report left it: a message come,
    /// flagged elsewhere (renamed), gone or a folder made, and they are made
    /// again; and at least every `VIEWS_AGAIN` whatever (`mail_as_before`).
    /// Unix only: it sets the time of directories, which Windows opens only
    /// with flags of their own, and renames to the Unix flags' names.
    #[cfg(unix)]
    #[test]
    fn a_quiet_report_leaves_the_views_while_the_mail_stays() {
        let root = std::env::temp_dir().join(format!("sioul-mail-as-before-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in ["new", "cur", "tmp", ".Archive/new", ".Archive/cur", ".Archive/tmp"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        let past = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let settle = || {
            for dir in ["", "new", "cur", ".Archive", ".Archive/new", ".Archive/cur"] {
                std::fs::File::open(root.join(dir)).unwrap().set_modified(past).unwrap();
            }
        };
        let account = "as-before@example.org";
        settle();
        assert!(!mail_unchanged(account, &root), "never looked at: made");
        assert!(mail_unchanged(account, &root), "as it was");
        for change in [
            &(|| std::fs::write(root.join("new/1.x"), "Subject: one\r\n\r\n").unwrap()) as &dyn Fn(),
            &|| std::fs::rename(root.join("new/1.x"), root.join("cur/1.x:2,S")).unwrap(),
            &|| std::fs::remove_file(root.join("cur/1.x:2,S")).unwrap(),
            &|| std::fs::write(root.join(".Archive/cur/2.x:2,"), "Subject: two\r\n\r\n").unwrap(),
            &|| ["new", "cur", "tmp"].iter().for_each(|sub| std::fs::create_dir_all(root.join(".Later").join(sub)).unwrap()),
        ] {
            settle();
            let _ = mail_unchanged(account, &root);
            assert!(mail_unchanged(account, &root));
            change();
            assert!(!mail_unchanged(account, &root), "changed: made again");
        }
        assert!(views_recent(Some(std::time::Instant::now())));
        assert!(!views_recent(None), "never made");
        let long_ago = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(VIEWS_AGAIN + 1));
        assert!(long_ago.is_none_or(|at| !views_recent(Some(at))), "made long ago: made again");
        // A making begun a little less than five minutes ago (after a slow mail look): made again, not ten minutes on.
        let nearly = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(VIEWS_AGAIN - 10));
        assert!(nearly.is_none_or(|at| !views_recent(Some(at))), "half a minute spared");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The first code in "Right now" says when the Porch must be made again
    /// by the clock: its message's time and how long it lasts; codes in other
    /// lanes, and messages without a code, say nothing (`codes_until`).
    #[test]
    fn the_first_code_to_expire_says_when_the_porch_is_made_again() {
        use sioul_core::codes::{CodeKind, OneTimeCode};
        use sioul_core::porch::Lane;
        let card = |minute: u32| sioul_core::card::Card::from_bytes(format!("From: Bank <no-reply@bank.example.org>\r\nDate: Tue, 10 Nov 2026 14:{minute:02}:00 +0000\r\nSubject: Your code\r\n\r\nYour code is 482913.\r\n").as_bytes()).unwrap();
        let code = |minutes: u32| Some(OneTimeCode { kind: CodeKind::Code, code: Some("482913".into()), expires_minutes: Some(minutes) });
        let item = |minute: u32, lane: Lane, code: Option<OneTimeCode>| Triaged { card: card(minute), lane, trust: sioul_core::trust::Trust::Verified, code, reasons: Vec::new(), priority: Priority::Average, checks: None, assessment: None };
        let at = |minute: i64| 1_794_319_200 + minute * 60;
        assert_eq!(codes_until(&[]), 0);
        assert_eq!(codes_until(&[item(0, Lane::People, None)]), 0);
        assert_eq!(codes_until(&[item(0, Lane::RightNow, code(10)), item(5, Lane::RightNow, code(3))]), at(8) + 1, "the first to go");
        assert_eq!(codes_until(&[item(0, Lane::RightNow, code(10)), item(1, Lane::People, code(2))]), at(10) + 1, "a code out of Right now");
    }

    /// A code's notice (`CodeView::notice`) offers Copy and Open on a
    /// computer (the mailbox's part 0): it is about its message, by its
    /// address, its file a hint (the unified mailbox's part 2), a click on it
    /// opening it too; it lasts until the code expires; a code its message
    /// does not print, Open alone.
    #[test]
    fn a_code_s_notification_opens_its_message() {
        use sioul_core::notice::Act;
        let code = view::CodeView { key: "/stand-in/mail/cur/1.U1-1.sioul".into(), address: "mid:code-1@example.org".into(), title: "Code from example.org".into(), code: Some("482913".into()), validity: None, warning: None, notice: sioul_core::notices::Notice::default(), expires: Some(1_794_000_000) };
        let notice = code.notice("Copy", "Open the message");
        assert_eq!((notice.about.as_str(), notice.hint.as_str(), notice.until), ("mid:code-1@example.org", "/stand-in/mail/cur/1.U1-1.sioul", Some(1_794_000_000)));
        assert_eq!(notice.actions.iter().map(|a| a.act.clone()).collect::<Vec<_>>(), [Act::Copy("482913".into()), Act::Open { address: "mid:code-1@example.org".into(), hint: "/stand-in/mail/cur/1.U1-1.sioul".into() }]);
        let without = view::CodeView { code: None, ..code }.notice("Copy", "Open the message");
        assert_eq!(without.actions.iter().map(|a| a.act.key()).collect::<Vec<_>>(), ["open"]);
    }

    #[test]
    fn file_addresses_reach_the_file() {
        // Unix paths: Windows' have a drive, and are said below.
        #[cfg(unix)]
        {
            assert_eq!(file_url(Path::new("/tmp/Réunion #2 100%.pdf")), "file:///tmp/R%C3%A9union%20%232%20100%25.pdf");
            assert_eq!(local_path(&file_url(Path::new("/tmp/Réunion #2 100%.pdf"))), PathBuf::from("/tmp/Réunion #2 100%.pdf"));
            assert_eq!(local_path("file://localhost/tmp/a%20b"), PathBuf::from("/tmp/a b"));
            assert_eq!(local_path("/tmp/plain"), PathBuf::from("/tmp/plain"));
        }
        // Windows' forms, both ways.
        assert_eq!(windows_slashed(r"C:\Users\me\a b.pdf"), "/C:/Users/me/a b.pdf");
        assert_eq!(windows_slashed(r"\\?\C:\Users\me"), "/C:/Users/me");
        assert_eq!(windows_slashed(r"\\server\share\a"), "//server/share/a");
        assert_eq!(windows_slashed(r"\\?\UNC\server\share\a"), "//server/share/a");
        assert_eq!(windows_path("/C:/Users/me/a b.pdf"), r"C:\Users\me\a b.pdf");
        assert_eq!(windows_path("server/share/a"), r"\\server\share\a");
    }

    /// A phone makes its notices through Java only (docs/android.md,
    /// "Notifications"): the notices' one call (`tell::tell_as`, `settle`)
    /// stops on Android before anything, and every caller of the doses' own
    /// path whose error would go to the status line (`tell`, `set_status`)
    /// stops on Android before it tries, so that a phone's status line never
    /// says "notifications are not made on Android yet" (seen on a phone on
    /// 16 October 2026: the pause to move, on by default, said it after 45
    /// minutes). Read in the sources, as the cfg of a phone's build cannot run here.
    #[test]
    fn no_notice_tried_on_a_phone_says_its_error_in_the_status_line() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let tell = std::fs::read_to_string(src.join("tell.rs")).unwrap();
        for one in ["pub(crate) fn tell_with(", "pub(crate) fn settle(", "pub(crate) fn start(", "pub(crate) fn again("] {
            let body = tell.split(one).nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
            let first = body.lines().nth(1).unwrap_or_default();
            assert!(first.contains("cfg!(target_os = \"android\")"), "{one} stops first on a phone: {first}");
        }
        let calls = ["notify::remind("];
        let mut checked = Vec::new();
        for entry in std::fs::read_dir(&src).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // The tests' own lines are no callers.
            let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            for (at, line) in lines.iter().enumerate() {
                if line.trim_start().starts_with("//") || !calls.iter().any(|call| line.contains(call)) {
                    continue;
                }
                // Its error said in the status line, within the lines after it.
                if !lines[at..(at + 4).min(lines.len())].iter().any(|l| l.contains("tell(") || l.contains("set_status(")) {
                    continue;
                }
                // The function it is in, from its first line.
                let start = (0..at).rev().find(|i| ["fn ", "pub fn ", "pub(crate) fn "].iter().any(|f| lines[*i].trim_start().starts_with(f))).unwrap_or(0);
                let before = lines[start..at].join("\n");
                let name = format!("{}:{}", path.file_name().unwrap().to_string_lossy(), at + 1);
                assert!(before.contains("cfg!(target_os = \"android\")") || before.contains("cfg(not(target_os = \"android\"))"), "{name}: a notice whose error goes to the status line is tried on a phone too");
                checked.push(name);
            }
        }
        // The doses due while closed.
        assert!(!checked.is_empty(), "{checked:?}");
    }

    #[test]
    fn programs_are_not_opened() {
        for name in ["setup.exe", "Facture.PDF.exe", "invoice.exe.", "invoice.exe ", "run.sh", "x.desktop", "a.lnk", "b.js", "c.terminal", "d.iso"] {
            assert!(sioul_core::links::is_program(name), "{name}");
        }
        for name in ["facture.pdf", "photo.jpeg", "notes.txt", "archive.zip", "exe", "README"] {
            assert!(!sioul_core::links::is_program(name), "{name}");
        }
    }

    #[test]
    fn new_sentences_read_in_both_languages() {
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            for id in ["attachment-program", "budget-origin-mail", "budget-origin-hand", "note-outside-notes", "setting-unknown-key", "reminders-entry-name", "reminders-entry-comment", "bank-rule-gone", "budget-line-gone", "mail-no-such-folder", "mail-not-in-accounts", "mail-move-needs-to", "list-read-only-mark", "import-bad-key"] {
                assert_ne!(tr.text(id, None), id, "{language}: {id}");
            }
        }
    }

    #[test]
    fn attachment_names_stay_in_their_folder() {
        assert_eq!(one_file_name("a/b\\c.pdf"), "a_b_c.pdf");
        assert_eq!(one_file_name(".."), "attachment");
        assert_eq!(one_file_name(""), "attachment");
        if cfg!(windows) {
            assert_eq!(one_file_name("C:evil.txt"), "C_evil.txt");
            assert_eq!(one_file_name("con.txt"), "_con.txt");
        } else {
            assert_eq!(one_file_name("C:evil.txt"), "C:evil.txt");
        }
    }

    /// A card answered "Leave as is" stays away at the next start: the
    /// window's object, as QML makes it in main.qml, holds the flags saved by
    /// the session before when the pages are made, before `start` runs, so
    /// that a page reading one as a property's first value reads it as saved
    /// (the Porch's cards came back at every start).
    #[test]
    fn a_flag_saved_reads_true_before_start() {
        sioul_core::config::stand_ins_only();
        let flag = "porch-join-left";
        // The session before: "Leave as is" pressed (`setViewFlag`), written as the window closes.
        let before = Shared::default();
        crate::work::set_view_flag(&before, flag, true);
        before.view_writer.flush();
        assert!(before.view_writer.wait_idle(std::time::Duration::from_secs(30)));
        // The next start: the window's object as CXX-Qt makes it, `start` not called yet.
        let window = SioulRust::default();
        let shared: &Shared = &window.shared.0;
        let read = crate::work::view_flag(shared, flag);
        // The other tests' folders as they were.
        let _ = std::fs::remove_file(crate::work::WorkState::path());
        assert!(read, "a flag saved reads true before start");
    }

    /// The pages' own lists and the Porch's cards are asked off the window's thread as each
    /// page opens (implementer 89's « Left », implementer 97): each kind has its ask arm, and
    /// the pages call no synchronous door for them; a card's answer is never "" (Asked.qml
    /// takes "" as « not known yet »), so « no card » is `{text: ""}`.
    #[test]
    fn the_pages_lists_and_the_porch_s_cards_are_asked_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let asks = source.split("fn ask_as(&self").nth(1).unwrap().split("\n    }\n").next().unwrap();
        for (kind, reads) in [
            ("\"papers-view\"", "crate::papers::view(&crate::mail::hidden_later(&shared))"),
            ("\"letters-view\"", "crate::letters::view_hiding(&crate::mail::hidden_later(&shared))"),
            ("\"share-withheld\"", "crate::share::withheld(false)"),
            ("\"github-invite\"", "\"text\": crate::extensions::github_invite()"),
            ("\"topics-card\"", "\"text\": crate::topics::card()"),
            ("\"spam-card\"", "\"said\": crate::spam::card()"),
        ] {
            let arm = asks.split(&format!("{kind} =>")).nth(1).unwrap_or_else(|| panic!("{kind}: no arm"));
            let arm = &arm[..arm.find("\n            \"").unwrap_or(arm.len())];
            assert!(arm.contains(reads), "{kind}: {arm}");
        }
        let pages = [
            ("PapersPage.qml", include_str!("../qml/PapersPage.qml"), vec!["sioul.papers()"]),
            ("LettersPage.qml", include_str!("../qml/LettersPage.qml"), vec!["sioul.letters()"]),
            ("PorchPage.qml", include_str!("../qml/PorchPage.qml"), vec!["sioul.shareWithheld()", "sioul.githubInvite()", "sioul.topicsCard()", "sioul.spamCard()"]),
        ];
        for (name, qml, doors) in pages {
            for door in doors {
                // Only as a stand-in's fallback (`direct`, behind `typeof … === "function"`).
                for (at, _) in qml.match_indices(door) {
                    let line = qml[..at].rsplit('\n').next().unwrap_or_default();
                    assert!(line.contains("typeof page.sioul."), "{name}: {door} called on the window's thread: {line}");
                }
            }
        }
    }

    /// I/O audit #8: the Porch's and the mailbox's acts are made by the mail acts' own worker
    /// (`Sioul::mail_act`, `Shared::mail_acts`), in the order pressed, never on the window's
    /// thread; an Undo pressed while one is still being made goes after it in that queue.
    #[test]
    fn the_porch_s_and_the_mailbox_s_acts_are_made_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let body = |name: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n    }\n").next().unwrap().to_string();
        for (name, act) in [
            ("    fn act(self: Pin<&mut Self>, key: &QString", "mail::act(qt, shared"),
            ("    fn act_many(self: Pin<&mut Self>", "mail::act_many(qt, shared"),
            ("    fn move_messages(self: Pin<&mut Self>", "mail::move_many(qt, shared"),
            ("    fn done(self: Pin<&mut Self>)", "PorchState::load(&path)"),
            ("    fn block_from(self: Pin<&mut Self>", "crate::mail::label_blocked(&key)"),
            ("    fn unblock(self: Pin<&mut Self>", "crate::senders::unblock(&entry)"),
            ("    fn set_standing_of(self: Pin<&mut Self>", "crate::senders::set_standing_of(&addresses"),
            ("    fn set_person(self: Pin<&mut Self>", "crate::senders::set_person(&key"),
            ("    fn opened(self: Pin<&mut Self>", "mail::opened(qt, shared, &key)"),
        ] {
            let f = body(name);
            let queued = f.find("self.mail_act(").unwrap_or_else(|| panic!("{name}: not on the acts' worker: {f}"));
            assert!(f.find(act).is_some_and(|at| at > queued), "{name}: {act} inside the act: {f}");
        }
        let helper = body("    fn mail_act(&self");
        assert!(helper.contains("shared.mail_acts.clone()") && helper.contains(".put(\"mail-acts\""), "{helper}");
        let undo = body("    fn undo(mut self: Pin<&mut Self>)");
        let (busy, queued, now) = (undo.find("!shared.mail_acts.idle()").unwrap(), undo.find("self.mail_act(").unwrap(), undo.rfind("mail::undo(&self.qt_thread()").unwrap());
        assert!(busy < queued && queued < now, "an act still being made: the Undo after it: {undo}");
        let closing = body("    fn flush(self: Pin<&mut Self>)");
        assert!(closing.find("mail_acts.wait_idle(").unwrap() < closing.find("mail::flush(").unwrap(), "the acts made before what waits is done");
    }

    /// I/O audit #11: each return to the app on a phone (`back_here`) and its start take the
    /// notices' and the home card's taps (Java's preferences, Kept with the KeyStore, an event's
    /// file among the calendars) on the taps' own thread, said back to the window in their order;
    /// a dose's stays where it was (frozen), first; the pauses' tick and a share's draft were on
    /// threads of their own already.
    #[test]
    fn the_taps_are_taken_off_the_window_s_thread_as_it_comes_back() {
        let source = include_str!("backend.rs");
        let body = |name: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n    }\n").next().unwrap().to_string();
        let taps = body("    fn take_taps(mut self: Pin<&mut Self>)");
        let queued = taps.find(".put(").expect("the taps' own thread");
        assert!(taps.contains("self.shared().taps.clone()") && taps.contains("\"taps\""), "{taps}");
        for call in ["crate::eventalarms::opened()", "crate::homecard::opened()"] {
            assert!(taps.matches(call).count() == 1 && taps.find(call).is_some_and(|at| at > queued), "{call} taken on the taps' thread: {taps}");
        }
        assert!(taps.find("qt.queue(").is_some_and(|at| at > queued), "said back to the window: {taps}");
        assert!(taps.find("crate::alarms::opened()").is_some_and(|at| at < queued), "a dose's tap as before, first: {taps}");
        let back = body("    fn back_here(mut self: Pin<&mut Self>)");
        for io in ["crate::kept::", "files::", "homecard::opened", "eventalarms::opened", "everywhere::started", "Config::load", "load_config("] {
            assert!(!back.contains(io), "back_here: {io} on the window's thread: {back}");
        }
        let tick = include_str!("pauses.rs").split("pub(crate) fn tick(").nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        assert!(tick.find("spawn_named(").is_some_and(|at| tick.find("everywhere::started(").is_some_and(|started| started > at)), "the pauses' tick on its own thread: {tick}");
        let take = include_str!("outside.rs").split("pub(crate) fn take(sioul").nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        assert!(take.contains("ask_draft(") && !take.contains("take_now("), "a share's draft made by the drafts' writer: {take}");
    }

    /// Implementer 97's leftover: a note made from its card (NotesPage's `makeNote`) is made on a
    /// thread of its own, its ties too, and answered by `note_made` with its token; the page no
    /// longer calls the old doors that wrote on the window's thread (but for a stand-in without it).
    #[test]
    fn a_note_made_from_its_card_is_made_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let made = source.split("    fn make_note(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        let spawned = made.find("spawn_named(").expect("a thread of its own");
        assert!(made.find("work::make_note(").is_some_and(|at| at > spawned), "{made}");
        assert!(made.find("note_made(").is_some_and(|at| at > made.find("qt.queue(").unwrap()), "answered on the window's thread: {made}");
        let work = include_str!("work.rs").split("pub(crate) fn make_note(").nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        assert!(work.contains("create_note(qt, shared, title, links_json)") && work.contains("create_note_in(qt, shared, folder, title)") && work.contains("link(qt, shared, &note, to)"), "{work}");
        let page = include_str!("../qml/NotesPage.qml");
        let asked = page.split("function makeNote(openIt)").nth(1).unwrap().split("\n    }\n").next().unwrap();
        let new_door = asked.find("page.sioul.makeNote(").expect("the new door");
        for old in ["page.sioul.createNoteIn(", "page.sioul.createNote(", "page.sioul.linkThings("] {
            assert!(asked.find(old).is_some_and(|at| at > new_door && asked[..at].contains("typeof page.sioul.makeNote === \"function\"")), "{old} only for a stand-in without makeNote: {asked}");
        }
        assert!(page.contains("function onNoteMade(token, path)"), "the answer heard");
    }

    /// Implementer 97's leftover: the Porch's calls' acts (a voicemail's inboxes read and its sound
    /// written out, a number blocked, Java asked) are made on a thread of their own (`calls_act`),
    /// answered by `calls_acted`; CallsSection.qml's old door only for a stand-in without it.
    #[test]
    fn the_calls_acts_are_made_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let act = source.split("    fn calls_act(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        let spawned = act.find("spawn_named(").expect("a thread of its own");
        assert!(act.find("calls_act_made(").is_some_and(|at| at > spawned) && act.find("calls_acted(").is_some_and(|at| at > act.find("qt.queue(").unwrap()), "{act}");
        let made = source.split("\nfn calls_act_made(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(made.contains("crate::calls::act(verb, json)") && made.find("crate::calls::refresh(").is_some_and(|at| at > made.find("spawn_named(").unwrap()), "{made}");
        let section = include_str!("../qml/CallsSection.qml");
        let asked = section.split("function act(verb, args, then)").nth(1).unwrap().split("\n    }\n").next().unwrap();
        let old = asked.find("section.sioul.callsAction(").expect("the stand-in's door");
        assert!(asked[..old].contains("typeof section.sioul.callsAct !== \"function\"") && asked.contains("section.sioul.callsAct(token"), "{asked}");
        assert!(section.matches("section.sioul.callsAction(").count() == 1, "no other synchronous act");
    }

    /// A file chosen in a dialog (on a phone, a document Android copies for Sioul first,
    /// `chosen::take`) is read off the window's thread: the key's import, the security key's
    /// certificate, the letters' scans, a letter's attachment looked at and attached, its page
    /// rendered with them, a bank's export. No invokable that reads one answers on the window's thread any longer; each is an
    /// act of `act_off` made on a thread of its own, the pages asking through ActsOff.qml, each
    /// old door only in a stand-in's place.
    #[test]
    fn a_file_chosen_is_copied_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        for gone in ["pgp_import", "letter_look", "letter_attach", "letter_preview", "letters_add", "import_bank", "import_bank_into"] {
            assert!(!source.contains(&["fn ", gone, "("].concat()), "{gone} answers on the window's thread");
        }
        let asked = source.split("    fn act_off(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        let chosen = asked.find("CHOSEN_ACTS.contains(").expect("the chosen files' acts set apart");
        let spawned = asked.find("crate::spawn_named(\"chosen\"").expect("on a thread of their own");
        assert!(chosen < spawned && asked[spawned..].find("chosen_act_made(").is_some_and(|at| at < asked[spawned..].find("return;").unwrap()), "{asked}");
        let made = source.split("\nfn chosen_act_made(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for (act, door) in [("\"pgp-import\"", "crypto::import("), ("\"letters-add\"", "crate::letters::add("), ("\"letters-link\"", "crate::letters::link("), ("\"letter-look\"", "crate::writing::look("), ("\"letter-attach\"", "crate::writing::attach("), ("\"letter-preview\"", "crate::writing::preview("), ("\"bank-import\"", "crate::bank::import(")] {
            assert!(source.split("\nconst CHOSEN_ACTS").nth(1).unwrap().split('\n').next().unwrap().contains(act), "{act} in CHOSEN_ACTS");
            assert!(made.find(act).is_some_and(|at| made[at..].contains(door)), "{act}: {door}: {made}");
        }
        // The bank's import: the budgets shown, then the payments matched said, after the import.
        let bank = made.split("\"bank-import\" =>").nth(1).unwrap();
        assert!(bank.find("crate::bank::import(").unwrap() < bank.find("show(qt, shared)").unwrap() && bank.find("show(qt, shared)").unwrap() < bank.find("say_matched_payments(").unwrap(), "{bank}");
        let certificate = source.split("    fn import_security_key_certificate(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(certificate.find("crate::spawn_named(").is_some_and(|at| certificate[at..].contains("securitykey::import_certificate(")), "{certificate}");
        for (name, page, act, door) in [
            ("AccountsPage.qml", include_str!("../qml/AccountsPage.qml"), "page.actsOff.act(\"pgp-import\"", "page.sioul.pgpImport("),
            ("LettersSection.qml", include_str!("../qml/LettersSection.qml"), "section.actsOff.act(\"letters-add\"", "section.sioul.lettersAdd("),
            ("LettersSection.qml", include_str!("../qml/LettersSection.qml"), "section.actsOff.act(\"letters-link\"", "section.sioul.lettersLink("),
            // Read or written at a press, its answer waited for (`act_off_made`).
            ("LettersSection.qml", include_str!("../qml/LettersSection.qml"), "section.actsOff.act(\"letters-folder\"", "section.sioul.lettersFolder("),
            ("HealthPage.qml", include_str!("../qml/HealthPage.qml"), "page.actsOff.act(\"health-professional\"", "page.sioul.healthForProfessional("),
            ("HowWasIt.qml", include_str!("../qml/HowWasIt.qml"), "popup.acts.act(\"task-read\"", "popup.sioul.task("),
            ("HowWasIt.qml", include_str!("../qml/HowWasIt.qml"), "popup.acts.act(\"felt\"", "popup.sioul.setFelt("),
            ("TaskPanel.qml", include_str!("../qml/TaskPanel.qml"), "panel.feltActs.act(\"felt\"", "panel.sioul.setFelt("),
            ("InvoicesTab.qml", include_str!("../qml/InvoicesTab.qml"), "tab.actsOff.act(\"invoice-again\"", "tab.sioul.invoiceAgain("),
            ("ProjectsPage.qml", include_str!("../qml/ProjectsPage.qml"), "page.actsOff.act(\"invoice-again\"", "page.sioul.invoiceAgain("),
            ("LetterEditor.qml", include_str!("../qml/LetterEditor.qml"), "editor.actsOff.act(\"letter-look\"", "editor.sioul.letterLook("),
            ("LetterEditor.qml", include_str!("../qml/LetterEditor.qml"), "editor.actsOff.act(\"letter-attach\"", "editor.sioul.letterAttach("),
            ("LetterEditor.qml", include_str!("../qml/LetterEditor.qml"), "editor.actsOff.act(\"letter-preview\"", "editor.sioul.letterPreview("),
            ("BankSection.qml", include_str!("../qml/BankSection.qml"), "section.actsOff.act(\"bank-import\"", "section.sioul.importBank("),
        ] {
            let at = page.find(act).unwrap_or_else(|| panic!("{name}: {act}"));
            assert_eq!(page.matches(door).count(), 1, "{name}: {door} only as the stand-in's door");
            let door_at = page.find(door).unwrap();
            // The door sits in the act's own call, or in the stand-in's helper the act names after it.
            assert!(door_at > at || page[door_at..].contains(act), "{name}: {door}");
        }
        assert!(!include_str!("../qml/main.qml").contains("sioul.importBank("), "the demo's step asks the act too");
    }

    /// The phone's tab « Par application » (PhoneMessagesSetup.qml) reads and writes its choices'
    /// file and asks Android for its SMS app off the window's thread: an act of `act_off`
    /// ("phone-messages", on the acts' worker), your other devices told when what travels
    /// changed; the tab asks through ActsOff.qml, its old door only in a stand-in's place.
    #[test]
    fn the_phone_s_tab_reads_and_writes_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let made = source.split("\nfn act_off_made(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let arm = made.split("\"phone-messages\" =>").nth(1).expect("the tab's act").split("\n        }\n").next().unwrap();
        assert!(arm.contains("crate::phonemsgs::call(&shared.hours, &text(\"verb\"), &asked[\"args\"].to_string())") && arm.contains("crate::share::exchange(qt, shared)"), "{arm}");
        let tab = include_str!("../qml/PhoneMessagesSetup.qml");
        let act = tab.split("    function act(verb, args) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(act.contains("setup.actsOff.act(\"phone-messages\""), "{act}");
        assert_eq!(tab.matches("setup.sioul.phoneMessages(").count(), 1, "the old door only as the stand-in's");
        assert!(act.find("setup.actsOff.act(").unwrap() < act.find("setup.sioul.phoneMessages(").unwrap(), "{act}");
        // The Porch's replies, take-backs and blocks too, a text's sending among them.
        let arm = made.split("\"texts\" =>").nth(1).expect("the texts' act").split("\n        }\n").next().unwrap();
        assert!(arm.contains("crate::texts::call(&shared.hours, &text(\"verb\"), &asked[\"args\"].to_string())") && arm.contains("crate::share::exchange(qt, shared)"), "{arm}");
        let porch = include_str!("../qml/PhoneMessagesSection.qml");
        for (act, door) in [("section.acts.act(\"phone-messages\"", "section.sioul.phoneMessages("), ("section.acts.act(\"texts\"", "section.sioul.texts(")] {
            assert_eq!(porch.matches(door).count(), 1, "{door} only as the stand-in's");
            let line = porch[..porch.find(door).unwrap()].rsplit('\n').next().unwrap();
            assert!(line.contains(act) && line.contains("() => "), "{line}");
        }
    }

    /// Implementer 97's leftovers: the Porch's conflict answered, an overlap set aside, the spam
    /// card put away and a step brought back are made by the Porch's and the mailbox's acts'
    /// worker (`act_off`, `Shared::mail_acts`), answered by `acted_off`; the pages ask through
    /// ActsOff.qml, the old doors only for a stand-in without it.
    #[test]
    fn the_acts_the_window_waits_for_are_made_off_its_thread() {
        let source = include_str!("backend.rs");
        let asked = source.split("    fn act_off(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        let queued = asked.find(".put(").expect("the acts' worker");
        assert!(asked.contains("shared.mail_acts.clone()") && asked.find("act_off_made(").is_some_and(|at| at > queued) && asked.find("acted_off(").is_some_and(|at| at > asked.find("qt.queue(").unwrap()), "{asked}");
        let made = source.split("\nfn act_off_made(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for (act, door) in [("\"conflict\"", "crate::pim::answer_conflict("), ("\"aside\"", "crate::pim::set_overlap_aside("), ("\"spam-card\"", "crate::spam::card_away("), ("\"bring-back\"", "work::bring_back(")] {
            assert!(made.find(act).is_some_and(|at| made[at..].contains(door)), "{act}: {door}: {made}");
        }
        assert!(made.contains("spam_changed("), "the spam's status said on the window's thread: {made}");
        // A batch of the lists' selection bar, made here too, the bar asking it off the window's thread (data-loss brief 3).
        assert!(made.find("\"batch\"").is_some_and(|at| made[at..].contains("crate::batch::apply(")), "{made}");
        let bar = include_str!("../qml/BatchBar.qml");
        let change = bar.split("    function change(asked) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(change.contains("bar.acts.act(\"batch\"") && change.contains("bar.acting = true"), "{change}");
        for (name, page, doors) in [
            ("PorchPage.qml", include_str!("../qml/PorchPage.qml"), vec!["page.sioul.answerConflict(", "page.sioul.setOverlapAside(", "page.sioul.spamCardAway("]),
            ("EventCard.qml", include_str!("../qml/EventCard.qml"), vec!["card.sioul.bringBack("]),
            ("TaskRow.qml", include_str!("../qml/TaskRow.qml"), vec!["row.sioul.bringBack("]),
        ] {
            for door in doors {
                for (at, _) in page.match_indices(door) {
                    let line = page[..at].rsplit('\n').next().unwrap_or_default();
                    assert!(line.contains(".actsOff.act(") && line.contains("() => "), "{name}: {door} only as ActsOff's stand-in door: {line}");
                }
            }
        }
        let acts = include_str!("../qml/ActsOff.qml");
        assert!(acts.contains("typeof acts.sioul.actOff !== \"function\"") && acts.contains("acts.sioul.actOff(token, name"), "{acts}");
        // The Porch's words of its notices (said, Done, Undo) go to the acts' worker, its
        // conflicts' rows to `ask`: the old door `notices` only as a stand-in's.
        assert!(made.find("\"notices\" =>").is_some_and(|at| made[at..].contains("notices_said(qt, shared, &text(\"verb\")")), "{made}");
        let said = source.split("\nfn notices_said(").nth(1).expect("notices_said").split("\n}\n").next().unwrap();
        assert!(said.contains("crate::notices::call(qt, shared, verb, json)"), "{said}");
        let porch = include_str!("../qml/PorchPage.qml");
        let doors: Vec<&str> = porch.match_indices("page.sioul.notices(").map(|(at, _)| porch[..at].rsplit('\n').next().unwrap_or_default()).collect();
        assert_eq!(doors.len(), 4, "said, Done, Undo, the conflicts' rows: {doors:?}");
        for line in doors {
            assert!((line.contains("page.actsOff.act(\"notices\"") && line.contains("() => ")) || line.trim_start() == "direct: () => ", "only as a stand-in's door: {line}");
        }
        assert!(porch.contains("kind: \"notices-agenda\""), "the conflicts' rows asked off the window's thread");
        assert!(porch.contains("onArrived: text => agendaSection.shownRows = ") && porch.contains("page.newOnes(agendaSection.shownRows)"), "the rows shown kept until the new answer (R100-2)");
        let asked_kinds = source.split("    fn ask_as(&self").nth(1).expect("ask_as").split("\n    }\n").next().unwrap();
        assert!(asked_kinds.find("\"notices-agenda\" =>").is_some_and(|at| asked_kinds[at..].contains("crate::notices::call(&qt, &shared, \"agenda\", &overlaps)")), "{asked_kinds}");
        // Review 98 R98-4: one ActsOff for the task list, handed to each row; a row given none
        // makes its own only at Bring back, never one per row.
        let row = include_str!("../qml/TaskRow.qml");
        assert!(row.contains("    property var actsOff: null") && !row.contains("ActsOff {\n        sioul: row.sioul"), "no ActsOff per row");
        assert!(row.find("aside.own = ownActs.createObject(aside").is_some_and(|at| at < row.find("aside.actsOff.act(\"bring-back\"").unwrap()), "its own made at the press alone");
        let list = include_str!("../qml/TasksPage.qml");
        assert_eq!(list.matches("readonly property ActsOff taskActs: ActsOff {").count(), 1, "one for the page");
        assert_eq!(list.matches("actsOff: page.taskActs").count(), list.matches("TaskRow {").count(), "handed to every row of the page");
    }

    /// I/O audit #10: Settings ▸ Sharing's acts that wait for the exchange running are made by
    /// their own worker (`share_act`, `Shared::share_acts`), each answered by `share_acted`
    /// with its token; the panels call them through ShareActs.qml, never their old doors but
    /// for a stand-in without `shareAct`.
    #[test]
    fn the_sharing_s_waiting_acts_are_made_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let body = |name: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n}\n").next().unwrap().to_string();
        let invokable = source.split("    fn share_act(self: Pin<&mut Self>").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(invokable.contains("shared.share_acts.clone()") && invokable.find(".put(").unwrap() < invokable.find("share_act_made(").unwrap(), "{invokable}");
        assert!(invokable.contains("share_acted(QString::from(&token)"), "answered by its token");
        // Said once (R97-13): the signal first, then the status line only for an answer no panel open heard.
        let (said, heard, line) = (invokable.find("share_acted(QString::from(&token)").unwrap(), invokable.find("if !answer_heard(&shared, &token) && !problem.is_empty() {").expect("the status line for what no panel heard"), invokable.find("sioul.as_mut().set_status(QString::from(&problem));").expect("said there"));
        assert!(said < heard && heard < line, "{invokable}");
        assert!(!invokable.contains("set_status(&qt, problem"), "never said twice: not before the panel hears it (R97-13)");
        assert!(body("fn answer_heard(").contains(".remove(token)"), "the mark taken out as it is asked: nothing kept");
        let closing = source.split("    fn flush(self: Pin<&mut Self>)").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(closing.find("share_acts.wait_idle(").unwrap() < closing.find("mail::flush(").unwrap(), "a sharing act pressed before the close is made first (R97-2)");
        let made = body("fn share_act_made(");
        for (act, door) in [
            ("\"never-add\"", "crate::share::change_never(&text(\"folder\"), true)"),
            ("\"never-remove\"", "crate::share::change_never(&text(\"folder\"), false)"),
            ("\"stop\"", "crate::share::stop("),
            ("\"part\"", "crate::share::set_part("),
            ("\"carried\"", "crate::share::set_notes_carried("),
            ("\"gone\"", "crate::share::confirm_gone("),
            ("\"medicines\"", "crate::share::take_out_medicines("),
            ("\"withheld-out\"", "crate::share::take_out_withheld("),
            ("\"device-files\"", "crate::share::remove_device_files("),
        ] {
            let line = made.lines().find(|l| l.trim_start().starts_with(&format!("{act} =>"))).unwrap_or_else(|| panic!("{act}"));
            assert!(line.contains(door), "{act}: {line}");
        }
        for (name, qml, doors) in [
            ("SharePanel.qml", include_str!("../qml/SharePanel.qml"), vec!["setShareNever(", "stopSharing(", "setSharePart(", "setNotesCarried(", "shareTakeOutMedicines(", "shareConfirmGone(", "shareTakeOutWithheld("]),
            ("PorchPage.qml", include_str!("../qml/PorchPage.qml"), vec!["shareTakeOutWithheld("]),
            ("RemovalAsked.qml", include_str!("../qml/RemovalAsked.qml"), vec!["deviceRemoveFiles("]),
        ] {
            for door in doors {
                for (at, _) in qml.match_indices(door) {
                    let line = qml[..at].rsplit('\n').next().unwrap_or_default();
                    assert!(line.contains("shareActs.act("), "{name}: {door} called on the window's thread: {line}");
                }
            }
        }
        let acts = include_str!("../qml/ShareActs.qml");
        assert!(acts.contains("acts.sioul.shareAct(token, name") && acts.contains("function onShareActed(token, problem)"), "{acts}");
        let answered = acts.split("function onShareActed(token, problem)").nth(1).unwrap();
        assert!(answered.find("acts.sioul.shareHeard(token)").unwrap() < answered.find("then(problem)").unwrap() && answered.contains("if (acts.hears && ") && acts.contains("property bool hears: false"), "heard only by a host that says it under its control, before it does (R97-13, R100-1)");
        // Review 100 R100-1: Settings' panels never hear (their one line is often out of sight,
        // wiped by the next answer) nor write a sharing act's refusal there: the status line says it.
        let porch = include_str!("../qml/PorchPage.qml");
        assert!(porch.contains("hears: page.visible"), "the withheld card hears while the Porch shows");
        let leave = porch.split("objectName: \"withheldLeave\"").nth(1).expect("the card's Leave").split("onClicked").next().unwrap();
        assert!(leave.contains("enabled: !page.shareActs.busy(\"withheld-out\", withheldCard.modelData.store)"), "Leave waits for the card's answer: {leave}");
        let panel = include_str!("../qml/SharePanel.qml");
        let acted = panel.split("    function acted(problem) {").nth(1).expect("acted").split("\n    }\n").next().unwrap();
        assert!(!acted.contains("panel.problem"), "a sharing act's refusal is not written into the panel's top line: {acted}");
        for (name, qml) in [("SharePanel.qml", panel), ("DevicesTab.qml", include_str!("../qml/DevicesTab.qml"))] {
            assert!(!qml.lines().any(|l| l.trim_start().starts_with("hears:") || l.trim_start().starts_with("shown:")), "{name}: its acts never heard");
        }
        let removal = include_str!("../qml/RemovalAsked.qml");
        assert!(removal.contains("deviceRemoveFiles(id), problem => host.reload())") && !removal.contains("host.problem = problem"), "{removal}");
    }

    /// Review 97 R97-13: a sharing act's refusal is said once. A panel on screen heard it
    /// (`share_heard`) and says it in its own line; the status line then says nothing. One
    /// nobody heard (a panel closed or gone) is said in the status line. The mark is taken out
    /// as it is asked: a second answer of the same token is not taken for heard.
    #[test]
    fn a_sharing_refusal_heard_by_its_panel_is_not_said_twice() {
        let shared = Shared::default();
        assert!(!super::answer_heard(&shared, "share part 1"), "nobody heard it: the status line");
        shared.share_heard.lock().unwrap().insert("share part 1".to_string());
        assert!(!super::answer_heard(&shared, "share part 2"), "another act's answer is not taken for heard");
        assert!(super::answer_heard(&shared, "share part 1"), "heard: the panel's line alone");
        assert!(!super::answer_heard(&shared, "share part 1"), "asked once: nothing kept");
        assert!(shared.share_heard.lock().unwrap().is_empty());
    }

    /// I/O audit #9: Mail's topics (their count and the filter's ticked ones) and an
    /// appointment's menu are asked off the window's thread (`topics-view`, `event-menu`);
    /// MailPage.qml and EventMenu.qml call their old doors only as a stand-in's fallback.
    #[test]
    fn the_mail_topics_and_an_event_s_menu_are_asked_off_the_window_s_thread() {
        let source = include_str!("backend.rs");
        let asks = source.split("fn ask_as(&self").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(asks.contains("\"topics-view\" => Arc::new(crate::topics::view)"), "topics-view");
        let menu = asks.split("\"event-menu\" =>").nth(1).expect("event-menu").split("\n            }\n").next().unwrap();
        assert!(menu.contains("crate::agenda::event_card(&shared, &key, start)"), "{menu}");
        for (name, qml, door) in [
            ("MailPage.qml", include_str!("../qml/MailPage.qml"), "sioul.topics()"),
            ("EventMenu.qml", include_str!("../qml/EventMenu.qml"), "sioul.eventCard("),
            ("ExtensionsTab.qml", include_str!("../qml/ExtensionsTab.qml"), "sioul.agendasSetup()"),
        ] {
            for (at, _) in qml.match_indices(door) {
                let line = qml[..at].rsplit('\n').next().unwrap_or_default();
                assert!(line.contains("direct:"), "{name}: {door} on the window's thread: {line}");
            }
        }
    }

    /// The Extensions page's acts leave the window's thread (review R-RL-11,
    /// R-MONEY-6): each runs on the page's ordered line, and none calls the
    /// extensions' module directly; the sync's refresh of the extensions too.
    #[test]
    fn the_extensions_page_s_acts_leave_the_window_s_thread() {
        let source = include_str!("backend.rs");
        for act in ["fn extensions_page(", "fn extensions_read_list(", "fn extensions_trust_source(", "fn extensions_list_preview(", "fn extensions_list_cancel(", "fn extensions_list_trust(", "fn extensions_list_forget(", "fn extension_disable("] {
            let from = source.find(&format!("    {act}self: Pin<&mut Self>")).unwrap_or_else(|| panic!("{act}"));
            let body = &source[from..from + source[from..].find("\n    }\n").unwrap()];
            let ask = body.find("shared.extension_choices.ask(move ||").unwrap_or_else(|| panic!("{act}: on the page's line: {body}"));
            assert!(!body[..ask].contains("crate::extensions::"), "{act}: nothing of the module before the line: {body}");
        }
        let now = source.split("\n    fn sync_now(mut self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(now.contains("crate::spawn_named(\"refresh\", move || crate::refresh::everything(&qt, &shared));") && !now.contains("crate::extensions::"), "the sync's refresh off the window's thread");
    }
}
