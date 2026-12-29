---
description: How Sioul is tested - each change tested by GitHub, four systems before each release, unit and integration tests against stand-in servers, the phone through adb, the sealed store's power-cut and full-disk tests, and the sharing's interrupted exchanges.
---

# How Sioul is tested {#testing}

Sioul keeps your mail, your appointments, your money and your medicines. This page says how its code is checked before it reaches you, and where the checks stop. What each part has been tried with for real, part by part: [What is built, and how far it was tried](status.md).

## On GitHub, on four systems {#ci}

Sioul's code is tested by GitHub on its own machines (`.github/workflows/`):

- **For each batch of changes, on Linux** ("Fast tests"): the tests that can see the changes run, on folders made empty for the run, and the window's pages; before them, the checks that read the files alone: every sentence exists in every language and reads, the sealed store is reached only through its door, no page prints a long text. The batch lands once they pass. Every test runs each night.
- **Each night, on Windows and macOS** ("Night tests"): every test but the window's, when something changed. What fails there is mended the next day.
- **Before each release, on Linux, Windows and macOS** ("Build on three systems"): the window and the command line are built as they are published, and every test runs, the sharing's longest simulations among them. The release is refused without it.
- **Android** ("Android"): the phone's package (an APK) is built and signed, checked for Android's 16 KB memory pages, and checked to hold no test build.
- **Coverage**: a run of its own, once a week, measures which lines the tests reach, and SonarQube Cloud reads the code for bugs and weak spots.

The developers' documentation is built with the website, its warnings counted as errors.

## Unit and integration tests {#tests}

Sioul has more than six thousand tests, written beside the code they check, in Rust. Most check one rule: a dose's doubt, an invoice's total, how a project's area is read. Others take a whole path: a message fetched, sorted onto the Porch and answered; a task made on one device and found on another; a sharing folder opened by a second device.

- **Twice, side by side**, before a change lands: the tests of one part run at once, as many as the machine has threads, then run again over the folders the first run wrote. A test that leaves something behind, or that depends on another, fails the second run.
- **In folders made for them**: a test that writes Sioul's files refuses to run in folders that do not carry the mark of folders made for tests. Your own files are never touched by a test run on your computer.
- **In both languages**: the window's tests run in French and with no language set, and compare words in the running language, never English text.
- **The window's pages**: 203 QML test files run each page and dialog on a stand-in for Sioul that records every call: a drag in the day view, a dose marked, a dialog's Back, nothing past a phone's edge. A test can run on the phone's own set of pages instead.
- **Before a version**: one script runs everything at once, on a fresh set of folders (`tools/final-pass.sh`), and the demo window is opened at a phone's size, in French, its pictures looked at.

## Stand-ins, never your accounts {#stand-ins}

Sioul's automated tests, the integration tests included, run against programs that imitate a service, never against anyone's personal accounts, real mailboxes or calendars. Real use and trials by hand are recorded apart, on the [status page](status.md):

- **Mail**: GreenMail, an IMAP and SMTP server made for tests, which accepts any login, run by hand on a computer for the tests that need a whole mail server.
- **Contacts and calendars**: in the tests, a CalDAV and CardDAV stand-in of Sioul's own (sync tokens, connections cut, slow answers, refusals); by hand, Radicale, a CalDAV and CardDAV server, started without passwords.
- **Google's tasks, Microsoft's sign-in, web pages**: small stand-in servers of Sioul's own, in the tests, that answer as the real service does, refusals and errors included.
- **A demo profile**: invented mail, people, appointments and money, made by a script (`make-demo.py`), for the window's pictures and for measuring its speed.

What is tried with a real service or device, and which, is said part by part on the [status page](status.md).

## The phone, through adb {#android}

GitHub builds, signs and checks the phone's package (above); what the phone does is tried on real devices instead, since Android's own behaviour (alarms, its background service, notifications, the texts' provider) cannot be imitated well. A trial package, under an application id of its own, is installed beside the Sioul in use, so that nothing of a trial reaches its data:

- **Installed and driven over USB** with Android's own tool, adb: each screen looked at from a fresh screenshot, nothing tapped blind.
- **Its log read** with logcat, where Sioul writes under the tag `sioul`; with **Settings ▸ Devices ▸ Diagnosis** turned on, a computer may read Sioul's files on the phone for a diagnosis, until it is turned off.
- **The phone's Java on a computer**: its classes are compiled and checked against Android's interfaces on a computer too (the JVM checks), each reader of the phone's files against a stand-in.

## What a power cut or a full disk does {#power-and-disk}

On a computer, Sioul seals what it keeps on the disk ([Privacy and security](privacy-security.md#what-stays-on-your-computer)). Its store is tested against the failures a disk meets:

- **A power cut at every step of a write** (`a_power_cut_at_every_step_leaves_the_old_content_or_the_new`): the write is stopped before the flush, before and after the rename, before and after its journal line; at each, the file reads back whole, either as it was or as it was written, never half.
- **A power cut while a list is folded** (`a_power_cut_while_a_list_is_folded_loses_nothing`).
- **A full disk** (`the_disk_full_keeps_the_old_file_and_versions_go_first`, `the_disk_full_in_the_middle_of_a_write`): the old file stays, and earlier versions are the first to make room.
- **A state file that no longer reads** is moved aside once and started again; a file of yours that no longer reads is never written over ([Your admin stays usable without Sioul](without-sioul.md#what-is-sioul-s-own)).

## Exchanges between devices cut short {#interrupted}

Your devices share through a folder a sync app carries, which may bring files late, in pieces, or twice ([Sharing between your devices](sharing.md)). The sharing is tested against that:

- **A round brought before the end of the one before** (`a_round_brought_before_the_end_of_the_one_before_loses_nothing`), and a full round read in part, which never makes what came before it known.
- **An exchange stopped half way**: what it wrote into your files is noted in a journal first, so that the next exchange never takes it for a change of yours and never sends it back with a later clock; a switch stopped half way doubles nothing (`a_switch_stopped_half_way_doubles_nothing`).
- **A pull from the server cut short**: the sharing folder read over WebDAV, never taken for a whole one (`a_first_look_cut_short_is_never_taken_for_a_whole_one`, `a_listing_cut_short_is_no_listing`); a calendar's first pull, resumed at the next sync (`an_interrupted_pull_resumes`).
- **A crash's leftovers**: a memory written ahead, drafts half saved, are swept once they are an hour old, never at once.

## Accessibility {#accessibility}

What exists, and what tests it, kept apart from what has not been tried:

- **What exists**: keyboard paths (Tab, the arrows, Enter and Space, and the Menu key in the Rules table) through the view switchers' tabs, the Rules table and a rule's card, among other pages; in the Rules table and a rule's card no letter key does anything, whatever the keyboard's layout; on a phone the pages take a layout of their own (the menu in a drawer, the Rules table in two lines a row); many controls carry names for screen readers, through Qt's accessibility.
- **What the automated tests check**: the QML tests drive pages by keys alone (the Rules table browsed and a rule made with the keyboard, the view switchers' tabs), lay pages out at a phone's width with nothing past its edge, and read the names some controls give screen readers.
- **A first automated pass with a screen reader's view** (December 2026): the window was run on a demo profile, on a display of its own, and read through the desktop's accessibility bus (AT-SPI) as a screen reader reads it: each control's role, name, states and relations on the Porch, Mail (the list, a message, a reply being written), Tasks, the Agenda, Contacts, Notes, every tab of Settings, the Rules page and an appointment's card; the keyboard's Tab order on each; Escape on a card; the window at 200%. It is a program reading what a screen reader would be told, **not a trial by disabled people, and no screen reader spoke**. It found that no row of a list could take the keyboard's focus, so that a message, an event, a contact or a note could not be opened without a mouse; that the focus went out of sight on long pages and was lost when a card closed; that search fields, the parts of a message being written, the text of a message read and some settings had no name; that some choosers were named by their value alone; that a mail row's "not read" and marks were shown only by a dot and icons; that a contact's row and a card had no name. Each of these was fixed, and the QML tests of the main pages now fail on any control they show without a name in words. What it left open: the rail's eighteen stops before a page, the title bar's controls last in the Tab order, a Porch section saying folded or unfolded only in its description, the account's colour on a mail row where several addresses mix, `Ctrl+1` to `Ctrl+0` on a layout whose digits need Shift (BÉPO, AZERTY), which this pass could not try. At 200% nothing was cut off or overlapping; long words are elided where a line has no room, their whole words kept for screen readers.
- **A recheck of that pass on the installed program** (11 December 2026, the same way: a demo profile, a display of its own, read through AT-SPI, no screen reader speaking): Tab reached the rows of the Porch, Mail, Tasks, the Agenda, Contacts and Notes; Space opened a row on the Porch, Tasks, the Agenda, Contacts and Notes; a list scrolled to the row Tab reached; Escape gave the focus back to the row that had opened a card or a pane; fields, a message's sender, a mail row's marks, contact rows and cards were said in words. It found three gaps: Space did not open a message in Mail (only Enter did); Up and Down scrolled the Porch instead of moving between its rows; on the Agenda's list, Up did nothing and Down lost the focus. They were fixed (December 2026): the arrows go from row to row in the lists of the Porch, Mail, Tasks, the Agenda, Contacts and Notes, past a row's own buttons and across the Agenda's days, Home, End, Page Up and Page Down with them, and Space and Enter open a message, on a computer's row and on a phone's ([Keys](first-steps.md#keys)). The QML tests now drive the Porch, the Agenda's list and Mail by these keys, at a computer's width and at a phone's, and check that the row the focus lands on is named in words. Still open from the recheck: while a message read in Mail is open, the focus sits where a screen reader cannot say it; after a page is changed with its key, the focus stays on the page left; Tab from a row goes on down the list before it reaches an open card's buttons.
- **What is not on record yet**: no trial with assistive technologies (screen readers, switch or voice control, magnification), nor with disabled users. Until there is one, nothing is claimed of how Sioul works with them.

### Help test Sioul's accessibility {#help-test-accessibility}

Sioul is made for people whom admin costs most, and it has not yet been tried by anyone who relies on assistive technology. If you use a screen reader (Orca on Linux, NVDA on Windows, TalkBack on Android), screen magnification or large text, switch or voice control, or a keyboard layout other than QWERTY (AZERTY, BÉPO, Dvorak…), your trial is the one this page lacks.

- **How**: [install Sioul](install.md) on a device you use, try what you would do anyway (read the Porch, your inbox for everything that needs your attention; add a task; make a rule), and say what worked and what did not in [an issue on GitHub](https://github.com/aurelienpierre/sioul/issues/new): your system and its version, the assistive technology and its version, what you tried, what you expected, and what happened. Issues are public: leave out anything personal, and any picture that shows someone's message.
- **What happens next**: each trial is recorded on this page and on [What is built](status.md), what works and what does not, with the date and the setup, and what is fixed is said in the release notes. Nothing more is claimed than what the trials show.

## Where the checks stop {#limits}

- Real services change without notice: a server that answers differently from its stand-in is found only in use, and said on the [status page](status.md).
- iPhones and iPads are not supported, so not tested.
- No trial with assistive technologies or with disabled users is on record yet; one automated pass read the window as a screen reader would be told it ([Accessibility](#accessibility)).
- macOS is tested by GitHub each night and before each release, but no person has run Sioul on it yet.
- The tests are written by the people and agents who write the code: an independent review of each larger change looks for what they missed, and its findings are fixed or listed.
