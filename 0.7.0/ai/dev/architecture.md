# Architecture

## Layers
- **`sioul-core`, a Rust library**: reading and judging mail, projects, the Porch, admin windows, contacts and calendars, tasks (`tasks`) and their plan (`plan`), notes (`notes`), links between everything (`links`), time spent (`timelog`), budgets, health, the spam filter every device runs (`spam`: its tokenizer, the messages' features, the table that scores them), translations. Everything the interface shows is decided and worded here (`view`, `taskview`), so the command line, the Qt interface and AI agents see the same thing.
- **`sioul` (`crates/sioul-cli`)**: the command line, first because agents and scripts use it too.
- **The Qt 6 interface (QML) through CXX-Qt** (KDAB; bridge API stable since 0.7, 0.10 in 2026). The sites (once called portals) use Qt WebEngine, on computers. The interface holds no logic. It is a library (`crates/sioul-app/src/lib.rs`), which the desktop program and Android's both run.
- **`sioul-sync`, the background service's library**: finding servers, the keyring, IMAP sync and what you do to messages on the server, sending through SMTP, IDLE watchers, the notifications, CalDAV and CardDAV, Google, Bitwarden, the extensions' engine, the sharing between your devices (`share`). The window runs its watchers; without it, `sioul watch` keeps the inboxes open and `sioul remind --watch` tells reminders; on Android, a service of its own keeps the phone in step ([android.md](android.md#in-the-background)).
- **`sioul-learn`, on every device**: the training of the spam filter and of the mail topics, on your own mail. Every device trains its own filter, phones and tablets included: the window and the command line depend on it on every system, a computer trains by itself as a job apart (`sioul spam train --by-itself`), and a phone in its background service (`crates/sioul-app/src/spam.rs`, `background_step`). It writes the table the Porch reads ([spam-filter.md](spam-filter.md), "Every device trains its own").
- **`sioul-manual`**: the user guide and the developers' notes, built into the programs: the window's « ? », `sioul docs` and the MCP server's `docs` tool give the same section ([manual.md](manual.md)).
- **Android** (`android/`): Qt for Android builds the window into an app; Java classes run what Android starts while the window is away (alarms, a background service, call screening, other apps' notifications), and ask Rust through `android/main.cpp` ([android-basics.md](android-basics.md), [android.md](android.md)).
- **An MCP server** for agents ([ai.md](ai.md)).

New to Rust, Qt Quick, CXX-Qt, Fluent or Android? [Start here](start-here.md) maps the code, and the guides beside it explain each tool as Sioul uses it, up to [a feature followed end to end](end-to-end.md).

## Without a server
The guide says it for everyone: [How Sioul is built](https://sioul.aurelienpierre.com/guide/how-it-is-built.html). Where the code does it:

- **No central database, no server of Sioul's**: each device keeps its own copy (below); what only Sioul keeps travels sealed through a folder a sync app carries, one file per device, the later change winning entry by entry by a hybrid logical clock (`sioul_sync::share`, [database.md](database.md)); Sioul reads and writes that folder itself only on a Nextcloud-style WebDAV server (`sioul_sync::remote`).
- **One configuration**: `config.toml` travels setting by setting, but for each device's own keys (`CONFIG_LOCAL` in `sioul_sync::share`: folders, time zone, the lists' rows (`rows`), `dnd.background`, `spam.train_here`, `device_kind`…) and each account's `maildir` and `history_weeks`; passwords stay in each device's keyring. What is said of one device from any device lives under `[device."<id>"]` (`sioul_core::device_said`: its name, what it is for, its cells by time, a phone's number and its calls).
- **The phone's background step** (`crates/sioul-app/src/steps.rs`, [android.md](android.md#in-the-background)): runs while `dnd.background` is on and sharing is set up (`steps::follow`); mail every fifteen minutes all day and every hour at night, whatever reaches the person (`steps::mail_every`, `mail_due`), each fetch followed by the rules, then the sorting on the server, the spam filter's moves and the mail filters, while this phone keeps it (`sorting::after_fetch`, the lease part `sorting`: a phone first, the computers leaving it to the phone); what a round fetches is told only as the matrix of what reaches the person lets it through.
- **Mail filters on the server, for every client**: run on the inbox's unread arrivals by the device that keeps the address's sorting, the computer in use, else a phone (the lease part `sorting`, `sioul_sync::sorting`), each message marked `$SioulFiltered` with CONDSTORE so that two devices never act on one message, a hand-over included ([client.md](client.md#filters), `sioul_sync::filters`).

## Storage: plain files wherever possible
- **Mail**: Maildir, readable by notmuch and mutt.
- **Calendars and contacts**: vdir, one `.ics` or `.vcf` per item, as pimsync and khal use.
- **Tasks**: VTODO files in the calendars' vdir; their links inside them (RFC 9253). **Links between things that cannot hold them**: `links.toml`. **Time spent**: one TOML file per month. **Today's choices** (weather, "not now"): `today.toml` in the state folder. SQLite and tantivy wait until plain files are too slow.
- **What links reach and the tie index**: kept in memory on each device and updated from what changed, file by file, never a second copy of the truth ([database.md](database.md#the-local-index)).
- **History**: a file another device changes is kept as it was, on this device, to be put back ([database.md](database.md#earlier-versions)).
- **Between your devices**: what only Sioul keeps (settings, senders, time, health…) travels as sealed records, one file per device, through a folder your sync app carries ([database.md](database.md)).
- **Projects**: your own Markdown files, and one file that names them, among Sioul's own lists ([notes-folder.md](notes-folder.md#what-lives-where)).
- **Every kind of data, one by one**: where it lives on the device and on servers, its format, what is Sioul's own, and the way out without Sioul's window: [formats.md](formats.md).

## The start

What a start shows first, on every system (details in [android.md](android.md#starting), where it costs most):

1. The application and the window's own objects are made; only the page shown is made, the others when first shown.
2. The window's `start` (main.qml's objects made, before the first frame) sets the last view this device kept (`lastview.rs`: the Porch, its overlaps and the tasks' lists as last shown, sealed in the cache, never shared), read off the window's thread, where the window has none yet. The pages show it and act on it at once, by stable ids, an act on what left meanwhile said and not done.
3. The jobs run on their threads (`backend::coalesced`): the Porch's (every mail folder's triage, kept between makings: `porch::TRIAGED`), the tasks' (the first reading of everything, then each update from what changed: [database.md](database.md#the-local-index); the plan; the views), the agenda's. Each fresh view replaces the last one in place, and the page acts again.
4. One change makes one run of each job: asks merge while a run goes on, and an ask that a run already under way will make anyway is left to it ([cxx-qt.md](cxx-qt.md#which-thread-does-what)).

The timing lines say each step on the device itself ([building.md](building.md#timing-lines-sioul-perf)).

## Protocols
- **Mail**: IMAP (RFC 9051, IDLE, CONDSTORE/QRESYNC), JMAP (RFC 8620/8621), SMTP submission.
- **Calendars and contacts**: CalDAV (RFC 4791) and CardDAV (RFC 6352), through a small client of Sioul's own (`sioul_sync::dav`). Tasks are VTODO with RFC 9253 relationships.
- **Discovery**: Mozilla ISPDB and providers' autoconfig, SRV records (RFC 6186), DAV well-known URLs (RFC 6764).
- **What is built of these**, what each feature needs from a server or another program, and how far each was tried: [compatibility.md](compatibility.md). Not built yet: CONDSTORE and QRESYNC to keep folders in step (CONDSTORE serves only the filters' claim on a message), JMAP, SRV records for calendars and contacts (mail's are read: [client.md](client.md), "Accounts: finding the servers").

## Crates, and their licences
| Use | Crate | Licence |
|---|---|---|
| Parsing mail | `mail-parser` | Apache-2.0 or MIT |
| Settings, state, the window's JSON | `serde`, `serde_json`, `toml` | MIT or Apache-2.0 |
| IMAP | `async-imap`, on `tokio` | MIT or Apache-2.0; MIT |
| TLS | `rustls` and `tokio-rustls` with `ring`; `rustls-native-certs`; on Windows and macOS the system's own verifier, `rustls-platform-verifier` (mail and HTTP alike: docs/servers.md) | Apache-2.0, ISC or MIT |
| Mozilla's certificate list, when a system has none | `webpki-roots` | CDLA-Permissive-2.0 (data) |
| HTTPS: finding servers, CalDAV and CardDAV, the sharing, Google, Bitwarden, an extension's requests, the weather, the map's tiles (through this device's own relay, `sioul_sync::tiles`), every request through one door (`sioul_sync::http`) | `ureq` | MIT or Apache-2.0 |
| Notifications | `notify-rust` on Windows and macOS (on Windows, the end of work's and the night's notices are messages of Sioul's icon in the tray, through Qt); on Linux and the BSDs, `dbus`, on connections of Sioul's own (`sioul_sync::bus`, as every D-Bus connection of Sioul's but the keyring's: never libdbus's own registration, whose process-wide locks a bus stuck at setup would hold; docs/android.md, "the keyring is the exposure left") | MIT or Apache-2.0 |
| Editing the configuration in place | `toml_edit` | MIT or Apache-2.0 |
| Password prompt | `rpassword` | Apache-2.0 |
| The command line's arguments | `clap` | MIT or Apache-2.0 |
| DKIM, SPF, DMARC, ARC, reverse DNS (with `hickory-resolver`) | `mail-auth` | Apache-2.0 or MIT |
| HTML mail made safe | `ammonia` (on `html5ever`) | MIT or Apache-2.0 |
| Antivirus for attachments | the system's ClamAV (Defender on Windows, through `windows`), optional | GPL-2.0 (a separate program, not shipped); MIT or Apache-2.0 |
| Writing: Markdown to HTML, the message built | `pulldown-cmark`; `mail-builder` | MIT; Apache-2.0 or MIT |
| Sending | `mail-send` | Apache-2.0 or MIT |
| CalDAV, CardDAV | Sioul's own small client (`sioul_sync::dav`), on `ureq` | — |
| XML: WebDAV's answers, banks' exports | `roxmltree` | MIT or Apache-2.0 |
| iCalendar, vCard | `calcard`, with `chrono` and `chrono-tz` for its time zones | Apache-2.0 or MIT; MIT or Apache-2.0 |
| Qt | `cxx-qt`, `cxx-qt-lib`, `cxx-qt-build`, on `cxx` | MIT or Apache-2.0 |
| PGP | `sequoia-openpgp` | LGPL-2.0-or-later |
| Keyring: the Secret Service (KWallet, GNOME Keyring), Windows' Credential Manager, macOS's Keychain, Android's KeyStore | `keyring` 3, and its `secret-service` 4 over `zbus` 4 on Linux, FreeBSD and OpenBSD (one session kept for reads; every call given up after its time limit); on Android, `android-keyring` with `ndk-context` | MIT or Apache-2.0; MIT or Apache-2.0; MIT; MIT or Apache-2.0 |
| Cryptography: Bitwarden's key derivation and encryption, its one-time codes (RFC 6238); the sharing's seal; Google's sign-in | `argon2`, `hkdf`, `hmac`, `sha1`, `sha2`, `aes`, `cbc`, `aes-gcm`, `chacha20poly1305`, `rsa`, `ciborium`, `zeroize`, `subtle` | MIT or Apache-2.0; `ciborium`: Apache-2.0; `subtle`: BSD-3-Clause |
| Base64; the devices' identifiers | `base64`, `uuid` | MIT or Apache-2.0 |
| Compression: notes and papers in the sharing folder, the spam filter's corpus | `flate2` | MIT or Apache-2.0 |
| Unicode normalisation: names of notes, the spam filter's words | `icu_normalizer` | Unicode-3.0 |
| The spam filter: its tokenizer's patterns; its language model, trained on computers (`sioul-learn`) | `regex`; `fasttext` | MIT or Apache-2.0; MIT |
| Phone numbers | Sioul's own table (`sioul_core::phones`) | — |
| Each system's folders (Windows, macOS) | `directories` | MIT or Apache-2.0 |
| The free space on a disk | `rustix` (Unix), `windows` | Apache-2.0 (with LLVM exception) or MIT; MIT or Apache-2.0 |
| Translations | `fluent-bundle`, `unic-langid` | Apache-2.0 or MIT |
| Dates | `jiff` | Unlicense or MIT |
| The Windows program's icon and details | `winresource` | MIT |
| Barcodes and QR codes for supplies, from an image or a camera | ZXing-C++ 3.2.1, its readers alone, kept at that release in `third_party/zxing-cpp/` (`tools/vendor-zxing.sh`) and compiled by `crates/sioul-app/build.rs` with `cc` ([supplies.md](supplies.md#codes)) | Apache-2.0 |
| Python filters (Virtual Secretary, mode B) | a separate process | — |

Qt is LGPL-3.0. Every licence above is compatible with Sioul's, GPL-3.0-or-later.

## Platforms
- **Linux first**: a Flatpak and an AppImage, made for each version by `.github/workflows/release.yml`.
- **Windows**: an installer, Qt beside the program. Maildir puts `:` in file names, which Windows forbids: there Sioul writes `!` instead, as mbsync does, and reads both (`sioul_core::maildir::INFO`).
- **macOS**: one `.dmg` for Apple silicon and Intel, signed ad hoc, not notarised.
- **Android**, packaged with each version since 0.0.2 and used daily on a phone (README, "Where it stands"), some parts of Sioul still missing there: an APK for 64-bit phones, Android 9 and later. Qt for Android, with the same window; sites open in the browser and PDFs in another app, since Qt WebEngine and Qt PDF do not exist there; Java for what Android starts without the window ([android-basics.md](android-basics.md), [android.md](android.md)).
- **Tested once for each batch of changes**, on Linux (`.github/workflows/fast.yml`, started by `tools/batch-ready.sh`), each night on Windows and macOS (`night.yml`), and whole, in release builds, before each version (`build.yml`, `android.yml`): [building.md](building.md#the-tests-on-github).

## Threads and I/O
**The rule:** no file, network, keyring or sealed-store access on the window's thread, and none while holding a lock that another thread waits on. What is needed is copied under the lock, the reading or writing is done outside it on a thread of its own, and the result is handed back ([cxx-qt.md](cxx-qt.md#which-thread-does-what) for the way back to the window). No global state: what threads share is owned by the program that starts them and handed to them, never a process-wide static.

**The time zone, the first so kept** (`sioul_core::zone`). The window makes a keeper (`zone::Zone`) as it starts, gives it to its own thread, and every thread started through `thread_names::spawn_named` (every thread of Sioul's, by that module's test) gets the keeper of the thread that started it (`zone::install`, `zone::here`). A thread of the keeper's own, `zone`, reads what names the zone and shows the result; every reader (`zone::now`, `zone::current`, the window's `zoneOffset`, asked for each cell of the agenda, the plan) copies the zone shown under a lock held for that copy alone: no file read, no wait on a reading. The keeper's thread looks:

- once a minute by itself: the configuration's stamp (its setting read again only when it changed), `/etc/localtime`'s link, and on a phone `zone.toml`'s stamp (read again only when it changed);
- when Android's word (`zone.toml`) goes stale, six minutes after it was said;
- at once when asked: the window back in front (`back_here`: a phone may have landed elsewhere), and the setting written here (`settings::change` → `zone::written`), which the keeper shows at once from the name written, before its thread reads the configuration again; a look begun before the setting was written is never shown.

A thread with no keeper (the command line, Java's threads on a phone, a test's) reads the zone itself, on its own thread and at most once a second, holding nothing another thread waits on; so does a thread of the window before the keeper's first look. A change of the system's zone that nothing announces is seen within a minute; before the keeper, every reader looked each second, under one lock all of them waited on, the window's thread included. Tests: `zone::tests` (a reader reads no file, threads started share the keeper, a slow look never holds a reader, a setting written is shown at once and never overtaken by an older look, the record and the system's change followed, `zone.toml` read again only when its stamp changed, the next look when the record goes stale).

**The store's counts** (`sealed::Counts`, `SIOUL_STORE_COUNTS`, [store.md](store.md#bench)) go the same way: the variable is read once where the window (`run`) or the command line (`main`) starts, and the counts are given to its thread and carried by `thread_names::spawn_named`, `try_spawn_named` and `spawn_scoped` with the keeper; a thread that does not carry them (Java's on a phone) counts nothing. That module's test refuses a thread started any other way outside the tests.

**Undo** (the status line's, and a contact merge's or cleaning's): what is in memory is done on the window's thread at the press (the act taken off the list and shown again, a draft given back, what waited simply never done); whatever puts files back goes to one worker, `Shared::undo_writes`, one Undo after the other in the order pressed (`mail::undo`, `mail::put_back`, `duplicates::undo`). The status line says « Undone », or what went wrong instead, once it is done. Tests: `mail::tests::an_undo_that_puts_files_back_goes_to_its_worker`.

**The Porch's and the mailbox's acts** (a message read, flagged, archived, moved, said spam or forged; several at once; a sender's standing, blocked or a person; the Porch's Done; a message opened, marked read, « read here only » answered by `messageOpened`) are made by one worker of their own, `Shared::mail_acts`, in the order pressed (`Sioul::mail_act`): each found its message's file, read the settings, renamed the file and wrote the journal on the window's thread before. An Undo pressed while one is still being made goes after it in that queue, so that it undoes that act and never an older one. Tests: `backend::tests::the_porch_s_and_the_mailbox_s_acts_are_made_off_the_window_s_thread`. The acts whose answer a page waits for go to the same worker through `actOff` (`ActsOff.qml`, answered by `actedOff`): a conflict of the agenda answered or set aside on the Porch, a word said of a Porch row's notices or taken back (« notices »: Dismiss, Mark read, Done, Undo; the row gone at once, back with why when the word was not said), the spam card put away, a step brought back from an event's card or a task's row (`backend::tests::the_acts_the_window_waits_for_are_made_off_its_thread`, `tst_actsoff.qml`); the task list has one `ActsOff` for all its rows (`TasksPage.taskActs`, review 98 R98-4), and a row given none makes its own at Bring back only. While a conflict's answer is being made, its Move mine and Keep both wait and a second press makes nothing (`PorchPage.conflictsAsked`, `NoticeRow.acting`; review 98 R98-5, `tst_porchsections::test_a_conflict_s_buttons_wait_for_their_answer`). The Porch's agenda conflicts are read as rows by `ask` ("notices-agenda", by the overlaps), no longer in a binding on the window's thread; the rows shown stay until the new answer comes, so that the mail lanes below never jump (review 100 R100-2, `tst_porchsections::test_the_agenda_s_rows_stay_until_the_new_answer`). A new note is made by a thread of its own (`makeNote`, `noteMade`), and so are the Porch's calls' acts (`callsAct`, `callsActed`: a voicemail's sound written out, a number blocked).

**Settings ▸ Sharing's acts that wait for the exchange running** (a part switched, the folders that never travel, notes carried by a sync app or not, a store confirmed gone, the medicines or a withheld store taken out, a device's files removed, the sharing stopped) are asked by `ShareActs.qml` (`shareAct(token, act, args)`) and made by one worker of their own, `Shared::share_acts`, in their order (`backend::share_act_made`); `shareActed(token, problem)` answers each, a problem said once (review 97 R97-13): in the panel's own line while it is on screen (`ShareActs.shown`; it tells Rust so during the signal, `shareHeard`), else in the status line, so that a panel closed or gone meanwhile loses nothing. A folder that never travels is added or taken out one at a time (`never-add`, `never-remove`), applied on the worker to the list as it is then, so that two edits pressed while an exchange runs compose. While an act waits, its control waits too (`ShareActs.busy`), and a part's switch shows the value asked until the answer (`ShareActs.asked`), then, answered with no problem, until a status read agrees (`SharePanel.partsHeld`, review 97 R97-12: a read made before the write never flips it back; a second read that still disagrees wins). The window's close waits up to ten seconds for an act pressed a moment before. They held the window's thread for as long as an exchange ran, network included, before. Tests: `tst_shareacts.qml`, `backend::tests::the_sharing_s_waiting_acts_are_made_off_the_window_s_thread`, `backend::tests::a_sharing_refusal_heard_by_its_panel_is_not_said_twice`.

**A page's lists** come through `ask(kind, args)` (`asked.rs`, `Asked.qml`): the page shows what it has at once and fills in on `answered`. Since 0.6.1 the wallet (`papers-view`), the letters (`letters-view`) and the Porch's cards (`share-withheld`, `github-invite`, `topics-card`, `spam-card`, a card's « nothing » said as `{text: ""}` since an empty answer means « not known yet ») go this way too (`backend::tests::the_pages_lists_and_the_porch_s_cards_are_asked_off_the_window_s_thread`), and so do Mail's topics (`topics-view`) and an appointment's menu (`event-menu`, the menu opening on the answer; `tst_eventmenu.qml`).

**On a phone, Android's main thread** (Sioul's own process: it delivers the screen's touches to Qt, whose window has a thread of its own) reads and writes no file either, since 0.6.1: the call screening runs alone in its `:calls` process, which has no window, so its decision stays on that process's main thread, where no touch waits and Android's five seconds hold ([android.md](android.md), "Calls"); the home screen's cards are drawn on one thread of their own, the broadcast held open (`HomeCard.inOrder`); a tap on a card or a notice and a press of « Too much » start Sioul first, then hand the tap over in memory, written on a thread of its own (`Kept.writeTextSoon`, `EventAlarms.opened`, `PauseMode.pressed`), so that the window's reading in the same process has it at once. As the window comes back (`back_here`) or starts, the notices' and the card's taps are taken through Java by the taps' own thread (`Shared::taps`) and said back to the window in their order; a dose's tap is still taken on the window's thread, until the doses' redesign. Checks: `android/jvm-checks/MainThreadCheck.java`; `backend::tests::the_taps_are_taken_off_the_window_s_thread_as_it_comes_back`.

## Known hurdles
- **Gmail**: full IMAP through OAuth is a restricted scope. Sioul's own key needs Google's restricted-scope review before it can ask for it; an unverified app lets 100 people in at most. Meanwhile, app passwords work, and so does signing in with Google with a key of your own ([google.md](google.md), "Mail").
- **Proton**: IMAP needs Bridge, a paid feature. On the free plan Proton is a portal.
- **Spamhaus**: queries through public DNS resolvers are refused; the free Data Query Service key works.

## Code style
- One task per function; early exits only for "nothing to do".
- Comments give the reason and the reference: the RFC, the paper, the document.
- Every rule the interface applies has a test, on invented mail using reserved example domains (RFC 2606) and no personal data.
