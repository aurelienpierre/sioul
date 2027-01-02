# Sioul

[![Fast tests](https://github.com/aurelienpierre/sioul/actions/workflows/fast.yml/badge.svg?branch=main)](https://github.com/aurelienpierre/sioul/actions/workflows/fast.yml)
[![Coverage](https://sonarcloud.io/api/project_badges/measure?project=aurelienpierre_sioul&metric=coverage)](https://sonarcloud.io/summary/new_code?id=aurelienpierre_sioul)

<img src="data/icons/sioul.svg" width="96" height="96" alt="Sioul's icon: a quill with a pen nib, cream on green.">

*Sioul* [siwl] is Breton for calm, peaceful, silent.

**Most software expects people to adapt to it. Sioul adapts the demands of the world to the person.**

Modern admin assumes someone always available and always at full strength. Sioul starts instead from what you can give today, your attention, your energy, your health and your rest, and fits work, institutions and money around it.

*Try it: [the latest version](https://github.com/aurelienpierre/sioul/releases/latest) for Linux, Windows, macOS and Android; it is young and changes often ([install](https://sioul.aurelienpierre.com/guide/install.html)).*

A letter from the tax office, the task it asks for, the appointment, the document, the person who sent it and the payment all belong to one matter. You do not have to keep their relationships in your head: Sioul keeps them.

**Sioul is a personal administrative environment.** It gathers what modern life scatters across mailboxes, websites, calendars, task lists, folders and banks, and brings forward only what belongs in your attention now. It is free software, and it runs on your own devices.

**It is not an ecosystem: it is a binding interface between open standards.** Your mail stays on its IMAP server, your agendas and tasks on CalDAV, your contacts on CardDAV, your files on WebDAV or any drive, your notes in Markdown, your sealed mail in OpenPGP, your passwords in Bitwarden, your security keys on WebAuthn and FIDO2. Sioul binds them through the links it keeps between the things they hold (a message, its task, its appointment, the person who wrote), and the people around you are never trapped in it: they keep their own standard tools. A parent brings the school timetable from Skolengo into a CalDAV calendar shared with the other parent, who reads it and adds to it with DAVx⁵, Thunderbird or Nextcloud, without Sioul. Planity's bookings become a calendar and an address book, GitHub's issues a task list, the same way. Sioul's mail filters sort your mail on the IMAP server itself, so that any other mail program finds it sorted. [Your admin stays usable without Sioul](https://sioul.aurelienpierre.com/guide/without-sioul.html).

**It is not a productivity app.** It does not try to make you do more, answer faster or keep up with everything: it tries to make admin ask less of you. It is designed as [an act of care](#an-act-of-care).

**It is made for the people who need it most, from research rather than taste.** Sioul is designed for the people for whom admin costs most, whose energy or thinking is limited or changes from day to day: neurodivergent people, including autistic people and people with ADHD; people affected by PTSD or the effects of trauma; people living with anxiety, depression or burnout; with ME/CFS (chronic fatigue syndrome), long COVID or another illness that limits energy or thinking; with an eating disorder; and everyone who knows admin anxiety, the dread that a letter, a form or a call from an office can bring: ADHD makes admin harder to start and to keep track of, PTSD can turn an office's demands into a reminder of harm, and the two often come together. Its design is trauma-informed: safety, predictability and choice come first, nothing surprises or blames you, and what you do can be undone wherever the service it reaches allows it. Its design decisions are grounded in published research: for each one, the notes say what the studies found, how strong their evidence is, and what that evidence led Sioul to build or to refuse ([what the research says](docs/research.md)).

**Website and user guide: [sioul.aurelienpierre.com](https://sioul.aurelienpierre.com/)**

![Sioul's window: the places on the left, one icon each, from the Porch to Health; on the right, the Porch, open until 17:00, with a confirmation link and a one-time code with its Copy button on top, then the new mail sorted into lanes (a project, from yourself, from people you know) and a chat's news.](website/docs/assets/screens/porch.png)

## You decide what gets through

The world does not get direct access to your attention. Mail, calls, messages from other apps, the websites you keep, reminders and doses all pass through the same rules, and you set them. Each kind of time in your day has rules of its own: work, your admin, leisure, meals, sleep, and the free time or the pause you take at the press of a button.

Some things come at once: the code you just asked a website for, a dose, a call from someone you chose. Some wait for their time: a client's mail waits for your working hours, the tax office's for your admin hours, and nobody's work reaches your evening. Some are shown where you look, on the Porch or on your phone's home screen, without a notification. Some never reach you, such as the senders you blocked. **Being shown is not being interrupted:** only what you allowed may interrupt you.

Most software lets each app decide when it may interrupt you. Sioul turns that around: you set the rules once, and they hold for your mail, calls, messages, sites and reminders, on your computer and on your phone: [what reaches you, and when](https://sioul.aurelienpierre.com/guide/notifications.html).

**Your devices follow your boundaries.** Your computer and your phone are two ways into the same rules, carried between them sealed by your own sync app. Do-not-disturb is one switch for every device: turned on at your computer, it holds on your phone, usually within minutes, and the other way round; a pause and Free time travel the same way. On an Android phone, Sioul screens calls by the same rules: a call from someone who may not reach you now goes to your voicemail, and the Porch tells you later who called. Sioul never answers a call and never listens. When you expect one, a click on any of your devices lets numbers nobody knows ring for an hour.

**A filter that learns what can wait.** Most spam filters keep an inbox tidy; Sioul's protects your attention. It learns from your own mail, on each of your devices, your phone too, when you ask and then by itself once a week while that device charges and is idle (a phone, while it shares with your other devices); what it learns stays on that device, and travels, sealed, only to a device of yours that does not learn. It judges strangers' mail only, and what looks like spam, or might be, waits in a folded queue on the Porch, without a count or a notification. Until you choose what it does with each verdict, it moves nothing.

## Letters back in your mail, sealed

The "secure mailboxes" of banks, health insurers, tax offices and job centres are a bad answer to a real problem. The problem: ordinary mail is not reliably encrypted end to end; servers encrypt it between them only when both agree, and it waits, readable, in every mailbox it reaches. The answer: each office built its own mailbox, behind its own login and its own code, and your own mailbox gets, at most, a note that something is waiting. Every office becomes one more place to remember, one more password and one more code: the kind of work that weighs most when memory, planning or energy run short, as they can with ADHD, depression, burnout or PTSD. And the stores behind these portals were not safe either: since 2020, breaches at France Travail, at two third-party payers of health insurance and at France Titres exposed the data of tens of millions of people.

Sioul does not support encryption for its own sake. OpenPGP, a key that never leaves your security key (on a computer, and on a phone held against it or plugged in), a password manager and second factors are there so that letters can come back to mail, sealed for you alone: no office then needs one store of everyone's messages, and on your side everything stays in one window. That depends on the office: Sioul can receive and send encrypted mail, but cannot make an office write it. Until offices do, Sioul gathers their portals in one place too. [Why, with the sources](https://sioul.aurelienpierre.com/guide/privacy-security.html#why-sioul-encrypts-mail).

## The other way round

| Most software | Sioul |
|---|---|
| Your obligations fill the day; your needs fit around them. | Your needs shape the day; the work fits around them. |
| Every app decides when it may interrupt you. | You decide what may reach you, and when; the rest waits for its time. |
| Each kind of thing has its own program, and you keep the links. | Each piece is tied to the others, and Sioul keeps the links. |
| A missed date becomes overdue work. | The plan starts again from today. Nothing becomes a debt. |

**These are not four interface choices. They are the four rules from which the rest of Sioul follows.** Mail, calls, the agenda, tasks, health, budgets and the phone are not separate modules side by side: they are the same four rules, each time applied to one kind of thing. They belong together because each one makes demands on the same limited attention: yours.

- **Your needs first, then the work.** You set your meals, your rest and your sleep first; they are kept free, and so is the time to get ready, get there and come back around each event. Each day you can say how it is (clear, haze or fog), and at its end whether it was too much, about right or too empty: the plan learns how much a day holds for you, and never guesses your state from what you do. The work goes in the hours you have given it, as one next step with its reason. Nothing is ever overdue.
- **A porch between the world and your attention.** Mail, the news from the "secure mailboxes" of banks and offices, chats: everything new waits on the Porch, sorted, and shown in the hours you chose. The question is not what has arrived, but what belongs in your attention now. Each message is checked first, genuine or forged, and the codes you just asked for come at once.
- **The software keeps the links.** Each matter you follow is a project (a tax return, a lease, a client's work): its mail comes to it by itself, and its tasks, events, notes and people are tied to it, on one line of time. You are no longer the glue between a mail program, a calendar, a task list, a folder and a bank's website. **Rules** are the automation on top of those links: you say once what Sioul does when something happens, and it acts across mail, agenda, tasks and calls. A missed call becomes a task "Call back …", done by itself once you have spoken with them; a bill that arrives makes its task; the tax office's mail joins its project as it arrives. They run on your own devices, the phone included, with no server, and travel between them sealed: [rules](https://sioul.aurelienpierre.com/guide/rules.html).
- **Nothing to be afraid of getting wrong.** No unread counts, badges, red or streaks; new mail makes no sound; ten seconds to undo what you move, delete or send; nothing is ever paid for you, and nothing is sent or deleted but what you asked for or set up, by an AI agent included. The words are chosen with the same care: reminders that neither call you ill nor praise you, stopping early said as the ordinary thing it is, no forced cheer, no talking down.

## When capacity changes

Sioul was designed first for people for whom administration is especially costly: autistic people, people with ADHD, people dealing with anxiety, trauma, burnout, depression or exhaustion, and people whose energy or cognition fluctuates. The same needs come with long COVID, ME/CFS and other conditions that limit energy, with an eating disorder or irregular eating, with caring for someone, with a bad stretch of life. Sioul works from what a day can hold, which changes, not from a diagnosis: it needs none, and guesses nothing about your state. You say what you can do, and it plans around that.

People with a disability or a long-term health condition work for themselves more often than others, and studies link ADHD to self-employment; working for yourself brings more admin. So Sioul also carries a small business, from a client's first mail to the paid invoice.

## What it does

- **Rules: automation across your standards.** Each rule says, in one sentence, what Sioul does by itself when something happens: a message arrives, a task is done, a call is missed. It acts across the boundaries between mail, agenda, tasks and calls (a message goes to its project, a missed call makes a task, a bill makes the task that pays it), on your own devices, each act said once, with Undo where it can be taken back. One table holds them all, on a place of its own, the last of the menu. A rule starts from a message, a call, a text, a task, an appointment, a paper, a letter, a payment, a supply, an invoice, a moment of the day and most other things Sioul keeps; no rule writes your health or your settings, none pays, and the one message a rule may send is an automatic reply you set up.
- **The Porch.** New mail from every address, checked (genuine or forged), sorted into lanes, and shown in the hours you chose, with the news of the sites you keep. The codes and links you just asked a site for come at once, quietly.
- **Hours set in advance**: working hours and hours for your own admin; every other time is leisure; your usual meals, naps and night are set beside them. Each address, site, budget and task is for one or several of them; the rest waits, out of sight. Who may reach you when is yours to set, list by list and time by time. While you sleep, nothing disturbs but what you let through, such as your doses.
- **One next step.** Tasks that wait for each other are ordered into the one step to take now, with its reason, placed in the hours meant for it. Starting is helped; stopping counts. The day is laid out around your meals and events, a step moved by dragging it, with two half-hours kept for you.
- **What a day holds.** What a task costs (thinking, feelings, anxiety, body and senses) and what it gives back can be rated, before or after. From the days you describe at their end, the plan learns how much a day holds for you, fills each day a little below it, and says in words why a day holds what it holds: never a number, a gauge or red. Closing the day takes a few taps, every answer optional, and nothing compares what was planned with what was done.
- **Meals, rest, sleep and medicines.** You set your meals (how many, when, how long, the time to get them ready), naps, bedtime, waking and the time to wind down; their times are kept free, with two notices at most, each once, and each can move for one day without a word asked. Nothing about food, portions or numbers is ever recorded or shown: no "missed", no praise. Each dose is reminded once, on the device you are using; a dose marked on one device is known on the others, and when Sioul cannot know, it says "check first" rather than "not taken". Sioul does not treat anything; it plans around the needs you set: [health](https://sioul.aurelienpierre.com/guide/health.html#meals-rest-and-sleep).
- **Working for yourself, from the client's first mail to the paid invoice.** A project per client, whose mail comes to it by itself; time counted while you work (the focus timer, with its own notification to pause or stop, or `1h30` noted after a call), also kept to learn how long things really take; what is left to bill always in view; the invoice made from that time in an editor that takes any other line and says what is missing before you issue it, numbered without gaps, with the mentions your country's law asks for (in France, « EI » after your name, the date or period of the service among them), kept as the PDF/A-3 it was issued as, carrying its Factur-X electronic invoice; the money expected in your budget until it is paid; a spreadsheet for your accountant. No time tracker, invoicing service or subscription beside it: [working for clients](https://sioul.aurelienpierre.com/guide/clients.html).
- **Everything in one window, tied together**: mail, agenda, contacts, notes, projects, time and invoices, budgets and bank accounts, papers and scanned letters, medicines, and the websites you have to check (banks, offices, chats), logged in once.
- **Notes that stay yours**: a folder of Markdown files, fully compatible with an Obsidian vault and with Nextcloud Notes: the same folder works in all three, side by side, nothing imported or converted. Sioul ties notes to tasks, mail and events with plain Markdown links: [notes](https://sioul.aurelienpierre.com/guide/notes.html#the-same-folder-as-obsidian-and-nextcloud-notes).
- **Yours**: your data stays on your devices, in plain files and in your own accounts, and travels between your devices sealed, through a folder your own sync app carries. There is no server of ours, and the code is free: a tool meant to lift the weight of administrative machinery cannot tie you to a service you cannot leave.

## Research and refusals

Each rule in Sioul comes from a chain: what studies observed, why, the rule it gives, what Sioul does, and what it refuses: [what the research says](docs/research.md), and [the research notes](docs/research/README.md), each study with how strong its evidence is. Sioul refuses, each time with the evidence, what other software does to people: streaks and points, "overdue" counts, repeated reminders, scores, charts and calendars of mood or energy, guessing capacity or mood from behaviour or a watch, schedules that move things without asking, an AI that sends, books or pays on its own. Not known yet: whether Sioul itself lightens admin. That is still to be measured, with the people who use it.

## An act of care

Sioul is the working counterpart of a book by the same author, *Design and Engineering, in Spite of Open-Source* ([free, in PDF and EPUB](https://editions.aurelienpierre.com/en/concevoir/)), whose conclusion is that to design is to care. It also describes what happens to the people least equipped for it: "First, everyone is conscripted to the computer, for tasks that got done fine without it; then the least equipped are technically set up to fail; then they are made to carry the blame." Everyday admin is where this happens most, and where Sioul applies the book's method. One test decides everything added to it: does it take work off the person, rather than move it somewhere else? As the book puts it, "a tool serves its user, or it betrays them".

## Where it stands

Sioul is young and changes often; it is used every day. Packages for Windows, macOS (Apple silicon and Intel), Linux (AppImage and Flatpak) and Android (64-bit phones and tablets, Android 9 and later) are on [the releases page](https://github.com/aurelienpierre/sioul/releases/latest): built and tested by GitHub, used daily on Linux and on an Android phone, little tried elsewhere yet. What differs on a phone: [docs/android.md](docs/android.md).

It is made by one person, in the open: no support is promised. Questions and reports are welcome in [GitHub issues](https://github.com/aurelienpierre/sioul/issues).

## Supporting Sioul

Sioul is free, with no account, no advertising and no tracker, and stays that way. It takes years of unpaid work, and it is part of how I make a living. If it helps you, you can pay for that work: monthly on [Liberapay](https://liberapay.com/aurelienpierre/donate) (no commission), or once with [PayPal](https://www.paypal.com/donate/?hosted_button_id=TXVMH9DQZ8H68). Nothing is unlocked by it and nothing is expected: there are no tiers and no early access. [More on the support page](https://sioul.aurelienpierre.com/support.html).

## Building

It needs Rust 1.92 or newer, a C++ compiler, on Linux the D-Bus and pcsc-lite development files, and, for the window, Qt 6.9 or newer with Qt Declarative, Qt WebEngine (with Qt WebChannel and Qt PDF), Qt Multimedia, Qt Positioning, Qt Location and Qt Image Formats. The packages for each system, and building on Windows and macOS: [Install](https://sioul.aurelienpierre.com/guide/install.html), and [docs/building.md](docs/building.md).

```
cargo build --release                         # sioul, the command line alone (no Qt needed)
cargo build --release -p sioul-cli -p sioul-app # both, the command line and sioul-app, the window
```

To find it in the application menu:

```
install -Dm755 target/release/sioul-app ~/.local/bin/sioul-app
install -Dm755 target/release/sioul ~/.local/bin/sioul
install -Dm644 data/com.aurelienpierre.Sioul.desktop ~/.local/share/applications/com.aurelienpierre.Sioul.desktop
install -Dm644 data/com.aurelienpierre.Sioul.metainfo.xml ~/.local/share/metainfo/com.aurelienpierre.Sioul.metainfo.xml
mkdir -p ~/.local/share/icons && cp -r data/icons/hicolor ~/.local/share/icons/
```

Install right after building: running the tests (`cargo test`) in between leaves programs built for testing in `target/release/`, which keep no password. `tools/install.sh` does both builds and the installs in one go, and refuses such a program (`tools/check-test-marks.sh`).

**Updating an installed Sioul on Linux**, from a checkout of `main`, keeping the previous programs beside the new ones to go back to:

```
git pull
cp ~/.local/bin/sioul ~/.local/bin/sioul.prev; cp ~/.local/bin/sioul-app ~/.local/bin/sioul-app.prev
tools/install.sh                      # builds each program alone, checks it, installs it into ~/.local
```

Then restart Sioul's window, and the AI clients that run `sioul mcp`. To go back: `mv ~/.local/bin/sioul.prev ~/.local/bin/sioul` and the same for `sioul-app`.

**The Android phone** ([docs/android.md](docs/android.md) lists what to install first: Qt for Android 6.11, the SDK and NDK r27c, Java 17, Rust's `aarch64-linux-android` target):

```
<Qt for Android>/bin/qt-cmake -S android -B build-android -G Ninja \
    -DCMAKE_BUILD_TYPE=Release -DQT_HOST_PATH=<desktop Qt> \
    -DANDROID_SDK_ROOT=<SDK> -DANDROID_NDK_ROOT=<NDK> \
    -DANDROID_SUPPORT_FLEXIBLE_PAGE_SIZES=ON      # once
cmake --build build-android --target apk
apk=$(find build-android -path '*/outputs/apk/release/*.apk' | head -1)
<SDK>/build-tools/<version>/apksigner sign --ks <your keystore> --out Sioul.apk "$apk"
adb install -r Sioul.apk                         # the phone plugged in, USB debugging on
```

Sign with the same key every time, or Android refuses the update and the phone must uninstall Sioul first, losing what it keeps. `adb install -r` keeps the phone's data. Never install an older Sioul over a newer one.

Try it on invented mail first:

```
cargo run -q -- --config examples/demo.toml porch
cargo run -q -- --config examples/demo.toml card crates/sioul-core/tests/fixtures/porch/03-forged.eml
cargo run -q -- --config examples/demo.toml --language fr budgets --maildir crates/sioul-core/tests/fixtures/money
```

Then the first steps with your own accounts: [First steps](https://sioul.aurelienpierre.com/guide/first-steps.html).

## Documentation

- **The user guide**, for using Sioul: [sioul.aurelienpierre.com](https://sioul.aurelienpierre.com/).
- **The design notes**, for working on it, in [docs/](docs/): the [design](docs/design.md), [what the research says](docs/research.md), the [architecture](docs/architecture.md), [building](docs/building.md), the [roadmap](docs/roadmap.md), and a note for each part. They are also on the website, under [For developers](https://sioul.aurelienpierre.com/dev/index.html).
- **The website itself** is in [website/](website/): `website/build.sh` builds it with Zensical.

## Developer and maintainer scripts

All in [tools/](tools/); most say how to run them in their first lines (`--help` or the header).

**Everyday**
- `tools/final-pass.sh`: the full check before a commit (tests of every crate, JVM checks, builds, messages, store door, QML lint and tests, rustdoc); logs in `~/.cache/sioul-final-pass/`. It trims the build cache with `tools/gc-target.py` (dry run by default; `--apply` prunes the oldest build units above 12 GiB).
- `tools/affected-tests.py BASE [HEAD]`: only the tests a change can reach (`--dry-run`, `--ci`).
- `tools/install.sh`: builds and installs the command line and the window into `~/.local`, refusing test-built programs (`tools/check-test-marks.sh`).
- `tools/qml-test.sh` and `tools/lint-qml.sh`: the window's QML tests and `qmllint` (build `sioul-app` first); `tools/qml-stand-in.py` and `tools/google-tasks-stand-in.py` are the stand-in servers the tests use; `tools/qml-docs.py` writes the QML reference page.

**Release**
- `tools/release.sh X.Y.Z [--tag]`: sets the one version (`[workspace.package]` in `Cargo.toml`), lets Cargo update the lock file for Sioul's own crates, and commits; `--tag` adds `vX.Y.Z`. Then `git push origin HEAD vX.Y.Z` starts the release workflow. Never edit versions by hand or by text substitution in `Cargo.lock`.
- `tools/check-holidays.py`, `tools/check-presets.py`, `tools/check-topic-presets.py`, `tools/check-word-packs.py`, `tools/check-sites.py`, `tools/check-colour.py`: data checks (some need the network), run before a release.

**Repository guards** (also in CI)
- `tools/check-messages.py` (every message in every language), `tools/check-plain-text.py` (outside words drawn as plain text), `tools/check-kept-rows.py` (no field taken away from who types in it), `tools/check-store-door.py` (no file call around the sealed store; `--lower` shrinks `store-door-allowed.txt`), `tools/check-modules.py` (clients and invoices ask each other only through their doors; `--lower` shrinks `modules-allowed.txt`), `tools/check-test-marks.sh` (no test hook in shipped programs).

**Generated assets**
- `tools/make-icons.py`, `tools/bundle-icons.py`, `tools/make-symbols-font.py`, `tools/make-weather-drawables.py`, `tools/make-shaders.sh`, `tools/vendor-zxing.sh`, `tools/screening-numbers.py`; `tools/sounds/` (reference sounds), `tools/einvoice/validate.sh` (e-invoice validation).

**Demos and measures**
- `tools/demo/` (`make-demo.py` builds a demo profile, `run.sh` runs on it, `screenshots.sh`), `tools/measure-idle.py`, `tools/measure-load.py`, `tools/measure-memory.py`, `tools/web-downloads-probe/`, `tools/e2e/notifications`.

**Phone**
- `tools/android-files.sh`: reads Sioul's private files over USB for a diagnosis ([docs/android.md](docs/android.md)).

## For technical readers

- **Every message checked on arrival**: SPF, DKIM, DMARC, ARC and reverse DNS, by Sioul itself. Forged mail is set aside with the reason; names borrowed from brands are caught, even written with look-alike letters.
- **Attachments scanned before they open**, by your system's antivirus: ClamAV on Linux and macOS, Microsoft Defender (through AMSI) on Windows.
- **HTML mail made safe**: nothing remote loads, nothing runs.
- **Security keys and Bitwarden**: on a computer, WebAuthn and FIDO2 keys (a YubiKey) in the sites you keep, and their logins filled from Bitwarden, read by Sioul itself and never written.
- **OpenPGP**, so that letters can come by mail again rather than through portals: signing and encrypting as you send, with Autocrypt and the Web Key Directory; your key can stay on a security key, on a computer, or held against a phone (NFC) or plugged into it (USB-C).
- **Sharing between your devices**, a phone included: each device keeps its own data; a folder that any sync app carries (Nextcloud, Dropbox, Syncthing, Google Drive, OneDrive…) passes changes between them, each device writing only its own file, sealed end to end (XChaCha20-Poly1305, the key made from your passphrase by Argon2id); notes and papers file by file; earlier versions kept on each device. No server of ours. [How it works, and what it protects](https://sioul.aurelienpierre.com/guide/sharing.html); the design: [docs/database.md](docs/database.md).
- **AI agents**, only if you connect one: `sioul mcp` serves an agent such as Claude Code what Sioul keeps on the computer it runs on, through the Model Context Protocol. It never pays, and writes to no one itself; it deletes only what you asked it to, each time with Undo in the window: an event of your own, a task, a draft, a money record, time noted, a routine, or a message, into its trash and never out of it unless you allow that.
- **Open standards and plain files**: IMAP, SMTP, CalDAV and CardDAV, tasks tied with RFC 9253's kinds of ties, written in lines of Sioul's own that servers keep, Maildir, TOML, and notes in Markdown, compatible with Obsidian vaults and Nextcloud Notes. Google's calendars, contacts and tasks, Outlook.com, Hotmail and Microsoft 365 sign in on Google's and Microsoft's own pages (OAuth 2.0 with PKCE, no password kept; Microsoft's not yet tried against Microsoft itself); Gmail too with a Google key of your own, else with an app password. What works with what, feature by feature, and how far each was tested: [Works with](https://sioul.aurelienpierre.com/guide/compatibility.html).
- **Rust**, with a **Qt 6** window in QML through CXX-Qt.

## Licence

GPL-3.0-or-later: see [LICENSE](LICENSE). Copyright © 2026 Aurélien Pierre.
