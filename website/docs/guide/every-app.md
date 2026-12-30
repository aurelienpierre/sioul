---
description: Sioul is not an ecosystem. It binds open standards together (IMAP, SMTP, CalDAV, CardDAV, WebDAV, Markdown, OpenPGP, Bitwarden, FIDO2, PDF and Factur-X), and the people around you keep their own tools. Which apps read and write what Sioul keeps, on Windows, Linux, macOS, iOS and Android; what to know before editing the same items elsewhere; and how to leave with everything.
---

# Without Sioul: every app that reads what you keep {#every-app}

*This page answers: which app, on which system, opens what Sioul keeps, and may it change it safely?* What Sioul needs from servers and programs: [Works with](compatibility.md). What stays usable without Sioul, and the way out: [Your admin stays usable without Sioul](without-sioul.md).

**Sioul is not an ecosystem.** It is a binding interface between open standards: IMAP and SMTP for mail, CalDAV and CardDAV for agendas, tasks and contacts, WebDAV for files, Markdown for notes, OpenPGP for encrypted mail, Bitwarden for passwords, FIDO2 and WebAuthn for security keys, PDF and Factur-X for invoices. What Sioul adds is the links it keeps between your things (this message is about that task, which prepares that appointment, with that person), and rules that act across those standards when something happens. Your things themselves stay in their standard places.

So **nobody around you is ever trapped in Sioul**, and neither are you:

- A school's timetable that an extension brings into a CalDAV calendar of yours is an ordinary calendar on your server. The other parent reads it, and writes in it if you let them, with their own phone's calendar through DAVx⁵, with Thunderbird, or in Nextcloud's web page. The same holds for a salon's bookings, or for the issues an extension brings from GitHub into a task list of yours.
- When Sioul files your mail into folders, it does so on your IMAP server: every other mail program on the same account finds it sorted the same way.
- Your notes are Markdown files in a folder you chose: Obsidian, Nextcloud Notes or any text editor open them, on any system.

## Who opens what {#who-opens-what}

**Reads and writes**: safe to change there. **Read only**: it reads them; a change saved there may lose what Sioul added (see [Good to know](#good-to-know)). **No**: nothing opens it on that system without Sioul.

| What | Standard | Windows | Linux | macOS | iPhone, iPad | Android |
|---|---|---|---|---|---|---|
| Mail, its folders and flags, what your filters sorted | IMAP, SMTP | Reads and writes: Thunderbird, Outlook, eM Client | Reads and writes: Thunderbird, Evolution, KMail, Geary | Reads and writes: Apple Mail, Thunderbird, Outlook | Reads and writes: Apple Mail, Outlook | Reads and writes: Thunderbird, FairEmail, your phone's mail app |
| Agenda (events) | CalDAV, iCalendar | Reads and writes: Thunderbird, Nextcloud's Calendar in a browser. Read only: classic Outlook with the CalDav Synchronizer add-in. No: the new Outlook, which has no CalDAV | Reads and writes: Thunderbird, Evolution, GNOME Calendar, Nextcloud. Read only: KOrganizer, Kontact, Merkuro | Read only: Apple Calendar, until tried. Reads and writes: Thunderbird, Nextcloud | Read only: Apple Calendar, until tried | Reads and writes: DAVx⁵ with any calendar app (Etar, Fossify Calendar, your phone's own) |
| Tasks | CalDAV, iCalendar | Reads and writes: Thunderbird, Nextcloud's Tasks | Reads and writes: Thunderbird, Evolution, Nextcloud. Read only: KOrganizer | Read only: Apple Reminders, until tried. Reads and writes: Thunderbird, Nextcloud | Read only: Apple Reminders, until tried | Reads and writes: Tasks.org, OpenTasks and jtx Board through DAVx⁵, Tasks.org on its own |
| Contacts | CardDAV, vCard | Reads and writes: Thunderbird. No: the new Outlook | Reads and writes: Thunderbird. Read only, until checked: Evolution, GNOME Contacts, KAddressBook | Reads and writes: Apple Contacts (an office's opening hours not checked yet) | Reads and writes: Contacts (the same) | Reads and writes: your phone's contacts through DAVx⁵ |
| Notes | Markdown files | Reads and writes: Obsidian, any text editor | the same | the same | Reads and writes: Obsidian, Nextcloud Notes | Reads and writes: Obsidian, Nextcloud Notes, Markor |
| Papers, paper letters and their scans | PDF, images, in your folders | Reads and writes: any file manager, PDF reader or image viewer | the same | the same | the same, once the folder is synced | the same, once the folder is in your phone's shared storage |
| Invoices you issue | PDF/A-3 carrying Factur-X (EN 16931) | Read only: any PDF reader; accounting tools that import Factur-X | the same | the same | the same | the same |
| Passwords | Bitwarden | Reads and writes: Bitwarden's apps and browser extensions (Sioul only reads your vault) | the same | the same | the same | the same |
| Encryption keys and encrypted mail | OpenPGP, PGP/MIME | Reads and writes: GnuPG, Kleopatra, Thunderbird | Reads and writes: GnuPG, Kleopatra, Thunderbird | Reads and writes: GnuPG, Thunderbird | not checked yet | Reads and writes: OpenKeychain, no longer developed |
| Security keys | OpenPGP card, FIDO2 | GnuPG uses the same key | the same | the same | — | OpenKeychain |
| Texts (SMS) | your phone's own messages | Read only: after `sioul texts export` | the same | the same | No | Reads and writes: your messages app |
| What only Sioul keeps: the lists of your papers and letters, bookmarks, budgets and money, clients' and patients' files, projects, time, settings | text files (TOML, Markdown), sealed on the disk | Read only: after `sioul store export` ([below](#leaving-with-everything)), in any text editor, spreadsheet or SQLite viewer | the same | the same | No | No |

Each app above was checked one of three ways, said app by app below: **source code read** (what it keeps of Sioul's lines, read in its published code), **documentation read** (the vendor's or the protocol's, for a closed app or one whose code was not read), or **tried with Sioul** (used with Sioul on a real account or device). An app checked only from documentation is never said to keep Sioul's lines.

### How each app was checked {#how-each-app-was-checked}

| App | How it was checked |
|---|---|
| Thunderbird (agenda, tasks, contacts) | source code read, 5 December 2026 |
| Evolution, GNOME Calendar (agenda, tasks) | source code read (evolution-data-server's calendar), 5 December 2026 |
| KOrganizer, Kontact, Merkuro | source code read (KCalendarCore), 5 December 2026 |
| Nextcloud's Calendar and Tasks | source code read, 6 October and 26 November 2026 |
| DAVx⁵, with OpenTasks, jtx Board, Etar and Fossify Calendar; Tasks.org | source code read, 5 December 2026 |
| Classic Outlook with CalDav Synchronizer | the add-in's source code read, 5 December 2026 (Outlook itself is closed source) |
| The new Outlook | Microsoft's documentation of the accounts it supports read, 5 December 2026: IMAP, no CalDAV or CardDAV |
| Apple Calendar, Reminders, Contacts, Mail | closed source: Apple's iPhone guide read (an iPhone adds CalDAV and CardDAV accounts); nothing says what they keep of Sioul's lines, so they are said "read only" until tried |
| The address books of Evolution, GNOME Contacts and KAddressBook | not read: they follow the vCard standard, and are said "read only" until checked |
| Mail apps (Thunderbird, Outlook, eM Client, Evolution, KMail, Geary, Apple Mail, FairEmail, your phone's) | the IMAP and SMTP standards they implement; their code not read. eM Client's own documentation not read either |
| Obsidian, Nextcloud Notes, Markor | Sioul's notes tested on files written as Obsidian and Nextcloud Notes write them; Obsidian's download page read for its systems |
| Bitwarden | tried with Sioul: a real vault, read in daily use since 6 October 2026; Bitwarden's download page read for its apps |
| GnuPG | tried with Sioul: keys and encrypted mail both ways, GnuPG 2.4; a YubiKey 5 on Linux, 8 October 2026 |
| Kleopatra, OpenKeychain | not tried: they use the same OpenPGP standard; OpenKeychain's own notice read (no longer developed) |
| SMS Backup & Restore, DB Browser for SQLite, spreadsheets | not tried: they read the formats Sioul's export commands write, which Sioul's own tests check |

Apart from the trials marked above, the apps in this table were not tried with Sioul, and none on every system listed; what is tried with a real service or device, part by part, is on the [status page](status.md).

## Good to know {#good-to-know}

Sioul writes a few lines of its own into your events, tasks and cards (their names start with `X-SIOUL-`): the time kept around an appointment, a task's project, the ties to a message or a note, a reminder you chose, an office's opening hours. The calendar standard asks every program to keep lines it does not know, and most do. Another program shows a plain event or task, with its time, its title and its place. When another program saves an item, here is what it can cost:

- **On an Android phone, with DAVx⁵**: Sioul's lines are kept, and DAVx⁵ never writes over a newer copy on your server. Three things still lose them. Changing "this and all following" events of a repeating event in the calendar app makes a new event, without Sioul's lines. Editing a task in jtx Board drops the task's tie to a contact card. A second line of categories on an event is dropped.
- **Thunderbird** keeps one line of each kind: an item with several ties keeps only one after Thunderbird saves it. Its development version keeps them all since November 2026.
- **KOrganizer, Kontact and Merkuro** merge several lines of one kind into one: read only for items with ties.
- **Outlook with CalDav Synchronizer** rewrites an item from Outlook's own fields: everything Sioul added is gone at its first change. Use its one-way setting (server to Outlook).
- **Sioul puts back what these three drop**: at its next look at your server, their change stays and Sioul's own lines return, on the server too. One exception: a meeting with other people, which Sioul never rewrites by itself. Tried on made-up items only: read only stays the safer choice.
- **Apple's Calendar, Reminders and Contacts**: not known yet. Read them freely; prefer changing Sioul's items elsewhere until they are tried.

In every case your event, your task or your card stays whole: its time, title, place, notes and people. What may go is only what Sioul added.

## Leaving with everything {#leaving-with-everything}

Most of what you keep is already outside Sioul:

1. **Mail, agendas, tasks and contacts are on your servers.** Point any program at the same accounts: everything is there.
2. **Notes, papers and letters are files in your folders.** Keep the folders.
3. **What only Sioul keeps** is sealed on a computer's disk, so that a lost disk or a backup in other hands gives nothing away. Write it out in clear, into an empty folder of yours, on a computer where Sioul runs:
   - `sioul store export --to <folder>`: everything, each in its standard format (Maildir, `.ics`, `.vcf`, TOML, JSON).
   - add `--clients` for your clients' and patients' files: their notes in Markdown, their attachments as they came, and their records as a SQLite database and as one spreadsheet (CSV) per kind of record, which DB Browser for SQLite, LibreOffice or any spreadsheet opens.
   - `sioul share export --to <folder>`: the sharing folder between your devices, opened with its passphrase, even on a computer that never shared.
   - `sioul texts export --to <folder>`: your texts, as the file SMS Backup & Restore puts back on a phone.
   - `sioul invoices export` and `sioul bookmarks export <folder>`: your invoices as a spreadsheet, your bookmarks as folders.

**What does not hold yet, said plainly:**

- No general-purpose tool opens Sioul's sealed files. Two things do: `sioul store export --from <copy> --to <folder>`, on any computer with Sioul, and, without Sioul, a small program in its repository, `tools/open-store.py`. Both need a way back kept beforehand in Settings ▸ Sealing: a passphrase or a recovery code (a security key too, for the first). With none, only your computer's keyring opens them. Their format is [written down](../dev/store-format.md), and every part of it is a published standard (XChaCha20-Poly1305, HKDF, Argon2id).
- A phone has no command line: on a phone alone, what only Sioul keeps is reached through Sioul. Your mail, agendas, tasks, contacts and notes are not concerned.
- Your rules and mail filters run only in Sioul: another program keeps their file but does not run them.
