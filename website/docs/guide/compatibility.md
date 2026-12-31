---
description: What Sioul works with, feature by feature - mail and calendar servers, Google, the apps you already use on the same accounts, Obsidian and Nextcloud Notes, sync apps, websites, Bitwarden, OpenPGP, antivirus, AI agents and the systems it runs on; what was tested, what is expected, and the known limits.
---

# Works with

*This page answers: will Sioul work with my servers, programs and devices?* What stays usable if you stop using Sioul: [Your admin stays usable without Sioul](without-sioul.md). Which app opens what Sioul keeps, system by system: [Every app that reads what you keep](every-app.md).

Sioul speaks open standards, so it works with most servers, and beside the programs you already use. This page says, feature by feature, what each needs, and how sure that is:

- **Tested**: tried with the server, program or device named.
- **Expected**: built to the standard they follow, not tried with them yet.
- **Limit**: what does not work, or works less, and why.
- **Not supported**: not built.

Nothing here goes beyond what is built. The standards behind each line, and where each test is recorded: [the design note](../dev/compatibility.md). Which of these parts are in the version you can download, and which only in the version being developed: [What is built, and how far it was tried](status.md).

## In short

| Area | Works with | How sure |
|---|---|---|
| [Mail](#mail) | any IMAP and SMTP server that takes a password over an encrypted connection; Gmail and Google Workspace with an app password, or by signing in with Google with a key of your own (for Workspace, the dependable way); Yahoo Mail with an app password; Outlook.com, Hotmail, Live, MSN and Microsoft 365 by signing in with Microsoft | **Tested** with a test server, and a real mailbox in daily use; **expected** elsewhere. Microsoft: **expected**, tried against stand-ins only. Yahoo: **tested** with a real account; Sioul cannot sign in to an account Yahoo offers no app password ([Yahoo Mail](first-steps.md#yahoo-mail)). **Limit**: a work or school Microsoft address may need its organisation's approval |
| [Calendars, tasks and contacts](#calendars-tasks-and-contacts) | any CalDAV and CardDAV server over HTTPS: Nextcloud (Murena's too), Radicale, Fastmail, Posteo, mailbox.org, iCloud, your host's | **Tested** with Radicale, and in daily use with Murena (Nextcloud) since 4 October 2026; **expected** with the others; sharing agendas and your availability, a child's events and inviting people tried against stand-ins only. **Limits**: iCloud's reminders; Baïkal must be set to Basic sign-in |
| [Google](#google) | calendars, contacts and Google Tasks, signed in on Google's page | **Expected**: tried only against stand-ins of Google Tasks and of Google's Calendar API |
| [Other apps on the same accounts](#other-apps-on-the-same-accounts) | Thunderbird and phone mail apps; Nextcloud Tasks, Tasks.org; DAVx⁵ with OpenTasks or jtx Board | **Expected**, from their code. **Limit**: a wait another app wrote in RFC 9253's own form, changed on Android through DAVx⁵ |
| [Notes](#notes) | Obsidian, Nextcloud Notes, any Markdown editor | **Tested** on files written as each writes them |
| [Sharing between your devices](#sharing-between-your-devices) | Nextcloud first ([where to get one](#where-to-get-a-nextcloud)); any app that keeps a folder in step: Nextcloud, Murena's eDrive, Syncthing, Dropbox, Google Drive, OneDrive… | **Tested** with a simulator of how sync apps behave, and with eDrive on a phone; **expected** with the others |
| [Sites](#sites) | websites that work in Chrome or Chromium: secure mailboxes, chats, calls; security keys | **Expected**; seen working with Proton Mail. **Limits**: on Android, no site notifications gathered, no camera, microphone or security key inside Sioul |
| [Logins and keys](#logins-and-keys) | Bitwarden (its cloud, your own server, Vaultwarden); OpenPGP with GnuPG and other mail programs | GnuPG **tested** both ways; Bitwarden **tested** with a real vault, in daily use (6 October 2026) |
| [Antivirus and scanned letters](#antivirus-and-scanned-letters) | ClamAV, Microsoft Defender, Tesseract and Poppler | **Tested** on Linux; Defender **expected** |
| [AI agents](#ai-agents) | Claude Code, Claude Desktop, other MCP clients that start a program | **Tested** on its own, and inside Claude Code (10 November 2026); its connection tested inside Claude Desktop on Windows (8 December 2026) |
| [GitHub](#github) | your issues and pull requests, read with a token, through its extension | **Not tested** with GitHub itself |
| [Systems](#systems) | Linux (AppImage, Flatpak), Windows 10 and 11, macOS 13 and later; Android 9 and later (an APK) | Linux in daily use; Windows built and tested by GitHub and run by a person with the extensions; macOS built and tested by GitHub, not yet run by a person; Android in daily use on one phone, with fewer parts ([Platform limits](#platform-limits)) |

## Platform limits {#platform-limits}

Sioul runs on Linux, Windows, macOS and Android, but not the same everywhere, and not tried as far everywhere. What you should know before choosing a system:

| Where | What is different or missing | How sure |
|---|---|---|
| **Windows and macOS** | the same window as on Linux; on Windows, with the window closed, reminders come only while Sioul runs in the tray | tested by GitHub each night, built and tested whole before each release; Windows **run by a person** (the Planity and Skolengo extensions, late November and December 2026), macOS **not yet**; the antivirus on Windows built, never run there |
| **Android: calls** | Sioul screens calls by your rules (an Android phone only; it never answers nor listens) | built, **not yet tried on a phone**: only checks on a computer |
| **Android: sites** | a site opens in a screen of Sioul's own, logged in once, or in your browser where the phone's web engine cannot carry it; Sioul gathers no site's notifications there, and gives no site the camera, the microphone, a security key or a passkey ([Sites](sites.md#on-a-phone-or-a-tablet)) | built |
| **Android: paper letters** | scans are not read (no OCR): the phone shows the letters a computer read | — |
| **Android: attachments** | no antivirus Sioul can call: attachments are not checked, and Sioul says so in the message | — |
| **Android: Bitwarden** | the vault opens with your master password and a code, never with a security key | — |
| **Phones and tablets: OpenPGP on a security key** | held against the phone (NFC) or plugged into its USB-C port | **tested against a stand-in card only**, not yet with a real key; on computers, tried with a real key on Linux, not yet on Windows or macOS |
| **Phones and tablets: what Sioul keeps** | sealed on the phone's disk only when you choose it (on a computer, from Sioul's first start), and no command line, so no AI agent | — |
| **Proton Mail through its Bridge** | not tried: Bridge's own certificate would have to be added to your system first; Proton Mail works as a [site](#sites) | **not tried** |
| **iPhone and iPad** | not supported | — |

What each part of Sioul is in, the published version or only the version being developed, and how far each was tried: [What is built, and how far it was tried](status.md).

## Mail

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| Finding your server | your address | Murena's, by hand; each step against stand-ins | providers that publish their settings, and those in Thunderbird's list; a domain of your own kept at a host the list knows (OVH's hosting mailboxes: `ssl0.ovh.net`), or whose records name its mail servers | a server found in your domain's records or by guessing is said so, to check; a name that is only an alias of your host's server is not offered: type the name your host gives. Not tried with a real mailbox at a host |
| Receiving and keeping mail | IMAP over an encrypted connection (port 993, or 143 with STARTTLS), your password | GreenMail, a test server; Murena, in daily use since 4 October 2026 | Fastmail, Posteo, mailbox.org, your host's, your own Dovecot; iCloud Mail with an app password | fetching changes nothing on the server; no unencrypted connection |
| Codes within seconds | IDLE, which most servers have | — | most servers | without it, Sioul looks every two minutes |
| Archive, delete, junk, move | MOVE, else UIDPLUS; folders marked by their purpose | GreenMail: archive, delete | most servers | without MOVE and UIDPLUS, the original stays marked as deleted until another program clears it; unmarked folders are found by their names, and a missing Trash, Junk or Archive is made |
| What other programs changed | CONDSTORE, which many servers have | Dovecot, a test server | any server | read, flagged, moved or deleted elsewhere: seen at each round. Without CONDSTORE, Sioul asks every message's flags each time, which is slower on very big folders |
| Sending | SMTP on port 465 (encrypted) or 587 (STARTTLS), your password | GreenMail | your provider's sending server | a copy goes into Sent (Gmail and Microsoft file their own); no unencrypted connection |
| Gmail and Google Workspace | an app password, which needs Google's two-step verification; or "Sign in with Google" with a Google key of your own, the dependable way for Workspace | its server reached by hand; its refusal of a usual password recognised, in tests; signing in with Google against stand-ins only | Gmail; Workspace domains, recognised by their mail servers | "All Mail" serves as the archive. Not tried against Google itself. Gmail's access is restricted by Google: not with Sioul's own key. Google's help says app passwords might not be available for a work, school or other organisation's account, with security keys as the only second step, or with Advanced Protection; Workspace no longer takes a user name and a password from other apps since 1 May 2025, office devices apart; a password change revokes every app password |
| Yahoo Mail | an app password, made on your Yahoo account's security page (login.yahoo.com/account/security, under "External connections"), which Yahoo offers only in a browser already used to sign in to Yahoo for several days in a row | its servers read from Thunderbird's list, and its refusal of a password recognised when receiving and when sending, in tests, against stand-ins only | yahoo.com and its country domains (yahoo.fr…), ymail.com, myyahoo.com, rocketmail.com | never your Yahoo account's own password; no sign-in on Yahoo's own page. Tried with a Yahoo mailbox on Windows in December 2026, until Yahoo refused its app password and offered no new one ([Yahoo Mail](first-steps.md#yahoo-mail)) |
| iCloud Mail | an app password, made at account.apple.com, under "Sign-In and Security", with two-factor authentication on | its refusal of a password recognised, in tests, against stand-ins only | icloud.com, me.com, mac.com | never your Apple Account's own password; not tried with a real iCloud account ([iCloud Mail](first-steps.md#icloud-mail)) |
| Outlook.com, Hotmail, Live, MSN; Microsoft 365 | "Sign in with Microsoft", on Microsoft's page; for Outlook.com, IMAP turned on in its settings; for work or school, your organisation's approval where it keeps Microsoft's defaults, and IMAP and Authenticated SMTP allowed for your mailbox | its sign-in, its IMAP and SMTP answers, against stand-ins only | Outlook.com and its country domains; Microsoft 365 domains, recognised by their mail servers | no password, app passwords included; "Unverified" on Microsoft's page until Sioul's publisher is verified; Microsoft's calendars and contacts are not reached. Not tried against Microsoft itself |
| Encrypted mail | OpenPGP, as PGP/MIME | GnuPG 2.4, both ways | Thunderbird, Proton, any program that reads PGP/MIME | see [Logins and keys](#logins-and-keys) |

**Not supported**:

- **Microsoft with a password or an app password**: Microsoft takes neither from mail programs any more (Outlook.com, Hotmail and Live since 16 September 2024; Microsoft 365's IMAP since 2022): Sioul signs in on Microsoft's page instead. **Microsoft's calendars and contacts**: Microsoft offers no CalDAV or CardDAV. Microsoft's national clouds (21Vianet in China, US Government).
- **Gmail with Sioul's own Google key**: Google restricts full mail access, and Sioul's key is not verified for it. Use an app password, or a Google key of your own ([Google](#google)).
- JMAP servers, POP3, and Exchange's own protocols.
- **Proton Mail through its Bridge**: not tried. Sioul trusts only the certificates your system trusts, so Bridge's own certificate would have to be added to your system first. Proton Mail works as a [site](#sites).

### The same mailbox in other programs

Thunderbird, your phone's mail app and the webmail see the same mailbox:

- Fetching marks nothing as read. Opening a message in Sioul marks it read on the server, as any mail program does.
- Archive, delete, junk and move reach the server ten seconds after you act, as real moves: other programs see them. **Junk** and **Not junk** also mark the message for the server's spam filter.
- What other programs do (read, flagged, moved, deleted) comes back to Sioul at each round.
- Your filters and your own spam filter sort the inbox on the server, so other programs find it sorted. The computer you are using does it at once. The rest of the time, while a phone keeps in step in the background, the phone does it, every quarter of an hour and every hour at night; otherwise the computer you used last, while Sioul or `sioul watch` runs ([How Sioul is built](how-it-is-built.md#mail-sorted-for-every-client)).
- Sioul makes a Trash, Junk, Archive, Sent or Drafts folder only when the server has none (never on Gmail, whose labels always exist), and deletes a folder you made only after asking, its messages moved to the server's own trash first.
- Replying from Sioul does not mark the message as answered on the server.
- Drafts are kept in Sioul and travel between your devices through the sharing; a copy of each goes to your server's Drafts folder, so other programs see it (an encrypted draft's copy is encrypted to your own key). A draft another program writes there stays that program's: Sioul does not take it as one of its own ([Writing](mail.md#writing)).

## Calendars, tasks and contacts

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| Finding your account | your address; else the server's address, given once | Murena's, by hand; Radicale | servers that publish the standard's addresses; Fastmail, iCloud, Posteo, mailbox.org and cPanel hosts are known | a redirection to another domain is not followed: give the server's address |
| Events and contacts, both ways | CalDAV and CardDAV over HTTPS, your password | Radicale, a test server; Murena (Nextcloud), in daily use since 4 October 2026 | Nextcloud elsewhere, Fastmail, Posteo, mailbox.org, SOGo, your host's; iCloud with an app-specific password | no unencrypted server. **Baïkal**: set its "WebDAV authentication type" to Basic: its default, Digest, is not supported |
| Only what changed | sync tokens, else each item's tag | Radicale; a stand-in in the tests | most servers | without sync tokens, every item's tag is compared at each round, which is slower |
| Tasks | task lists | Murena (Nextcloud), in daily use since 4 October 2026 | servers whose calendars take tasks, Nextcloud's among them | **iCloud**: reminders upgraded since iOS 13 are not reachable by any CalDAV program. **Google**: through Google Tasks ([below](#google)) |
| Steps, waits, links, kinds, costs | a server that keeps what it is given, lines it does not know included | Murena (Nextcloud), in daily use since 4 October 2026 | servers that store tasks as they are sent, Nextcloud's among them | other apps may drop some of them when they save a task ([below](#other-apps-on-the-same-accounts)) |
| A task pinned to a time | an event in a calendar that holds events, tied to the task both ways | its parts, in tests | servers whose calendars take events, Nextcloud's among them | the time is not the task's start, which servers that check (Nextcloud's) refuse with a time when the date asked has none: it is a time block, an event in the calendar you choose, else in the one new events go into, which every calendar app shows ([Tasks](tasks.md#pinned-to-a-time)). Moved or deleted in another app, the task follows at the next sync. Not tried at Google yet, which adds your default reminders to each block |
| New lists, calendars and address books; renaming them; a calendar's colour and its removal | the standard's requests to make, rename and remove them | stand-ins only | Nextcloud and most servers | at Google, calendars through its Calendar API and task lists through Google Tasks ([below](#google)); no new address book there. A removed calendar is kept first as a dated `.ics` copy on your device |
| Contact categories | the card's own categories | cards written as Nextcloud writes them | Nextcloud Contacts (its groups); DAVx⁵ set to keep groups as categories | groups kept as cards of their own (Apple's way, and DAVx⁵'s other setting) are not read as categories: such a group shows as a card |
| Contacts from a file | a vCard file (`.vcf`, versions 2.1, 3.0 and 4.0) or a CSV file (`.csv`) | files written for the tests | files as a phone, Google, Outlook or a Nextcloud write them | a contact already here, by the same address or the same number, is completed, never doubled; on Android, the file is opened with Sioul from where it is ([Contacts](contacts.md#importing)) |
| Invitations | received by mail; your answer goes back by mail | Radicale, an invitation answered | the organiser's own mail program, whatever it is | your answer is kept on your own line in the copy your calendar holds; whether a server that schedules meetings itself also writes to the organiser then is not checked |
| Inviting people | a meeting you organise, its guests in it (RFC 5545), each told as its file says (RFC 6638 §7.1, `SCHEDULE-AGENT`): made in Sioul, an invitation (iTIP, RFC 5546) in your drafts; made elsewhere, sent by your server when it schedules meetings itself (RFC 6638, `calendar-auto-schedule`), a new place or title asked of it (`SCHEDULE-FORCE-SEND`, §7.3), else in your drafts | stand-ins only: a server that says it schedules, a plain one, one that answers with an error | Nextcloud sends them itself for a meeting made elsewhere, for the address of your account there, in a calendar of your own (sabre/dav, read: it honours `SCHEDULE-AGENT=CLIENT` and `SCHEDULE-FORCE-SEND`); Radicale, Baïkal's default and calendars on this device: from your drafts | a calendar shared with you: a meeting made elsewhere is not changed there, since whether its server tells your guests there depends on its version (Nextcloud from version 30 does, its sources show; 29 does not); a meeting made in Sioul there, from your drafts; one whose owner its server does not say: likewise. Every address your server knows you by counts as yours. **Google**: its CalDAV says it supports scheduling in part, and its documentation does not say whether it emails your guests; a meeting made elsewhere in a Google calendar is not changed from Sioul unless Google's server answers Sioul's check clearly that it schedules, and a meeting made in Sioul there is drafted, which Google would also mail if it ignored `SCHEDULE-AGENT=CLIENT`: not tried against Google ([Agenda](agenda.md#inviting-people)) |
| Sharing an agenda | the server's own sharing: on Nextcloud, its sharing and publishing (`oc:invite`, `oc:share`, `cs:publish-calendar`); at Google, the calendar's access rules, through its Calendar API | stand-ins only | Nextcloud, with people and groups of the same server, anyone else by the read-only link; Google | another server shares only if it says it shares as Nextcloud does; else its line says "This server does not share from Sioul." ([Agenda](agenda.md#agendas-on-their-servers)) |
| Sharing your availability | your server's own way where one fits: at Google, a calendar shared for busy times only (`freeBusyReader`) or its public free/busy; Fastmail's free/busy link; a booking page (Nextcloud's Appointments, Google's appointment schedules); elsewhere, a calendar of busy blocks your devices keep, shared on a Nextcloud with a user, a group, a user of another Nextcloud or by its link | stand-ins only | Nextcloud (another Nextcloud's users from version 32), Google, Fastmail; booking tools that read a calendar's link (cal.com) | Google shows your events' exact times, without the time you keep around them; a calendar of blocks is as fresh as the last device of yours that brought it up to date ([Agenda](agenda.md#your-availability)) |
| A child's event taken | a copy in your own agenda, tied to the child's event (`RELATED-TO`, `URL`, Sioul's `X-SIOUL-LINK`), its UID derived from the child's; who takes it written as Sioul's own line (`X-SIOUL-TAKEN-BY`), never as a guest; where Sioul cannot write the other parent's agenda, an invitation (iTIP) drafted for them, marked `SCHEDULE-AGENT=CLIENT` | stand-ins only | servers that keep the lines they are given, Nextcloud's among them; the other parent's own mail program, for the invitation | not tried against Google, Outlook or Nextcloud; whether Google keeps Sioul's lines on events is not checked, and where a server drops them, the UID alone ties the copy ([Agenda](agenda.md#childrens-events)) |
| A calendar file (`.ics`) | a file of events (iCalendar), and Sioul chosen to open such files | files written for the tests: a time zone, an organiser, alarms | bookings, tickets and the files sites let you download | a megabyte at most; tasks in it are left out, and an answer or a cancellation is read from mail only; no answer goes to its organiser ([Agenda](agenda.md#a-calendar-file)) |
| A calendar by its web address | a calendar published as an `.ics` file at an `https://` address (`webcal://` is read as `https://`) | stand-ins only: redirects, a page in place of a calendar, an answer too large, answers as Moodle gives them | Moodle and PRONOTE timetables where the school lets you export them, any calendar published as a file; France's public holidays (Etalab's files) and school holidays (the Ministry of Education's), ready-made | read only, and each device reads it by itself; ten megabytes and twenty thousand events at most; an address inside your own network is refused. Not tried with a real address ([Agenda](agenda.md#calendars-by-their-address)) |
| Your people | nothing on a server | — | — | never written into a contact card (no vCard `RELATED` line), so other apps do not see them; they travel between your devices sealed, through Sioul's own sharing ([Contacts](contacts.md#household)) |
| Changed in two places at once | each item's tag | a stand-in in the tests | any server | the server's version wins; yours is kept among the earlier versions, to put back from the window, and the status line says so |

## Google

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| Signing in | Google's page, in your browser | its parts, in tests | Google | not yet tried with Google itself. With a Google key of your own left "in testing", Google ends each sign-in after seven days ([the design note](../dev/google.md#your-own-google-key)) |
| Calendars | Google's CalDAV; to make, rename, recolour, remove and share them, Google's Calendar API (a Google key of your own needs it turned on) | a stand-in of the Calendar API | Google | no tasks in a Google calendar; a Google account's main calendar is never removed; Google adds your default reminders to every event, and shifts events written without a time zone |
| Contacts | Google's CardDAV | — | Google | Google keeps the older vCard: labels, birthdays without a year and newer fields are lost, said before a contact moves there; no new address book |
| Tasks | Google Tasks | a stand-in of Google Tasks | Google Tasks | Google keeps a title, notes, done or not, a day, and one level of steps; the rest is greyed in the task's form, with why |
| Gmail | an app password, or "Sign in with Google" with your own key | see [Mail](#mail) | | |

## Other apps on the same accounts

Your tasks, events and contacts are standard: every app on the same server shows them. What an app keeps of Sioul's own lines when it saves a task is up to that app. This was read in their source code on 6 and 8 October 2026, not tried with Sioul yet:

| App | Steps | Waits | Links, kinds, costs, ratings | How sure |
|---|---|---|---|---|
| Nextcloud Tasks, on the web | shown as subtasks | kept | kept | **expected** |
| Tasks.org, with its own CalDAV sync | shown as subtasks | kept | kept | **expected** |
| Tasks.org or OpenTasks, through DAVx⁵ | shown as subtasks | kept as Sioul writes them since 27 October 2026; a wait in RFC 9253's own form (another app's) shown as a step, and written back as one when the phone changes the task | kept | **expected**; for Murena's account manager, **tested** with a replay of its code (below) |
| jtx Board, through DAVx⁵ | shown as subtasks | kept as Sioul writes them since 27 October 2026; one in RFC 9253's own form dropped when the phone changes the task | kept | **expected** |
| Android's calendar, through DAVx⁵ (events) | — | — | kept | **expected** |
| TaskNotes for Obsidian, through tasknotes-caldav | not checked | **read backwards**: it writes a wait in the task that waits, the other way round from RFC 9253, so Sioul shows the other task as the one waiting ([Tasks](tasks.md#waits-in-other-caldav-programs)) | not checked | **limit** |
| Thunderbird, Apple's Calendar and Reminders, Evolution, KOrganizer | not checked | not checked | not checked | an app that rewrites a task from only what it understands drops the rest |
| Google Tasks | one level | not kept | not kept | **limit**: greyed in Sioul, with why |

!!! warning "Waits on Android, through DAVx⁵"
    With OpenTasks, Tasks.org or jtx Board through DAVx⁵, changing on Android a task tied to another by a wait in RFC 9253's own form (as another app writes it), even ticking it done, turns the wait into a step, or drops it. Sioul's own waits, as it writes them since 27 October 2026 (and rewrote once those it wrote before), stay as they are.

!!! note "Murena's account manager, on /e/OS"
    Its version of October 2026 (on ical4j 3.2.13) crashed uploading a task that held a link, a kind or a project as RFC 9253 writes them, then synced that list neither way. Since 27 October 2026 Sioul writes those under its own names, and rewrote once, in its own form, the tasks and events already on your server; they read the same here. Checked with a replay of the account manager's own code on stand-ins of a real list (every task passes, twice), not yet on a device itself. If a change made on Android before was stuck there, untick the list in the account manager and tick it again: the list comes down whole, that change lost, so note which task it was and mark it again.

## Notes

Fully compatible with an Obsidian vault and with Nextcloud Notes, side by side: [Notes](notes.md#the-same-folder-as-obsidian-and-nextcloud-notes).

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| An Obsidian vault | the vault chosen as Sioul's notes folder | files written as Obsidian writes them (wikilinks, embeds, tags, front matter, aliases, its trash) | Obsidian, on the computer and on the phone, through your sync | Sioul never reads Obsidian's own settings (`.obsidian`) |
| Nextcloud Notes | the Notes folder of your Nextcloud, synced to the device | files written as Nextcloud Notes writes them (`.txt` or `.md`, categories as folders) | Nextcloud Notes on the web and in its phone apps | Sioul reads the synced folder, not Nextcloud's Notes app: the folder must be on the device |
| Any other editor | plain Markdown files | — | any | a note changed elsewhere while open in Sioul is kept beside it, "(conflict …)", never written over |

## Sharing between your devices

Sharing needs only a folder that a sync app keeps in step between your devices: new files, and files that grow, must reach the others some day. Nothing has to be renamed, deleted or locked. How it works: [Sharing between your devices](sharing.md).

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| The sharing folder, on a computer | a folder your sync app keeps in step | a simulator of how sync apps carry files: every change both ways (as Nextcloud's client, Dropbox, Google Drive and OneDrive do), late and out of order, older copies put back, files kept online only | Nextcloud's client (Murena's too), ownCloud, Syncthing, Dropbox, Google Drive, OneDrive, iCloud Drive, pCloud, Seafile | files kept online only: set the sharing folder to stay "always on this device" |
| The sharing folder, on Android | Android's access to all files; a folder the sync app keeps on the device | Murena's eDrive 1.9.2, on /e/OS: the folder came at its next full scan | Nextcloud's app, Syncthing, FolderSync, Autosync | eDrive carries only Documents, Pictures, Music…: share through `Documents/Sioul`. It never deletes what was deleted elsewhere: count on room twice over. Only eDrive is asked to look at once; other apps bring changes at their own pace, often each half hour |
| Notes and papers, carried by Sioul | a notes folder that no sync app carries (for papers, once Sioul's lists have moved: papers' and letters' folders that no sync app carries) | the simulator | — | refused where a sync app already carries that folder. Recognised: Nextcloud, Dropbox, Syncthing, and folders named ownCloud, Sync, OneDrive, pCloudDrive or Seafile. **Not recognised**: Google Drive, Insync, rclone, MEGA: leave Notes off where they carry your notes |
| Changed on two devices | — | the simulator | — | a note changed in different places is put together; otherwise both versions are kept, one named "(conflict …)"; the sync apps' own conflicted copies are never read |

### Where to get a Nextcloud {#where-to-get-a-nextcloud}

Nextcloud is the sync backend Sioul is tested with, and the only one Sioul reaches itself, over WebDAV: as a backup when a sync app on Android is late, or with no sync app at all, Sioul keeping the folder in step itself ([why](sharing.md#when-the-sync-app-is-late)). Any Nextcloud account does; the same account can also hold your calendars, tasks and contacts. Sioul's own files are small: a few megabytes, more if you share your notes and papers.

| Where | Free | Paid | Notes |
|---|---|---|---|
| [Murena](https://murena.io/signup), France | 1 GB | 20 GB to 2 TB | the account Sioul is tested with; mail, calendars, contacts and files in one |
| [Zaclys](https://www.zaclys.com/), France | a free plan | 12 € a year | a small French host of free software |
| [CHATONS](https://entraide.chatons.org/), France | depends on the host | depends on the host | a collective of ethical hosts: search for "cloud" or "Nextcloud" |
| [Hetzner Storage Share](https://www.hetzner.com/storage/storage-share/), Germany | — | from 1 TB | Nextcloud kept up by Hetzner, in its data centre in Falkenstein |
| [Nextcloud's own list](https://nextcloud.com/sign-up/) | 2 to 5 GB | more space, a server of your own | hosts in several countries; the paid offers fund the free accounts |
| [Your own server](https://nextcloud.com/install/) | — | — | Nextcloud is free software; a small server or a Raspberry Pi is enough for one person |

Checked on 6 October 2026. Offers change: read each host's terms, and where your files are kept, before you choose.

**For patients' data**, a health professional needs a host certified to keep them, whose certificate covers its Nextcloud: [Health data and a certified host](health-data.md#choosing-a-nextcloud-host).

## Sites

Sites run in Qt WebEngine, the engine of Chromium, in a profile of their own, apart from your usual browser.

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| Websites | — | Proton Mail's web app, in use | sites that work in Chrome or Chromium | signing in with Google inside a site may be refused: Google blocks sign-ins in embedded browsers |
| Staying logged in | the site's cookies and storage, kept; each page closed as a browser closes its tabs when Sioul quits | a test page that keeps its login as Discord does | most sites | Sioul killed (a crash, the power cut) loses what its pages held |
| Notifications | the site's own | — | any site that notifies | kept for your hours ([Sites](sites.md#notifications-at-your-pace)) |
| Calls | the microphone, the camera and the speaker, allowed per site; sharing a screen, a window or nothing, chosen in Sioul's dialog | sharing the screen: a test page, on a screen nobody sees | the calls of chats and video sites that work in Chrome | full screen is not available |
| Security keys (FIDO2, WebAuthn) | a USB key such as a YubiKey; on Linux, Qt WebEngine built with udev (Fedora's is) | a YubiKey 5, on Linux, in one site and for a Bitwarden vault | GitHub, Google, Proton, Bitwarden | passkeys kept in a phone or in the system: not on Linux and macOS. On Windows, Windows' own dialog asks. A plain touch shows nothing in Sioul |
| Downloads and PDFs | — | — | — | downloads go to your downloads folder; a PDF opens in the site's view |
| Logins from Bitwarden | see [Logins and keys](#logins-and-keys) | | | |
| On Android | Android's web engine (Android System WebView), version 120 or later | — | — | a site opens in a screen of Sioul's own, logged in once, or in your browser where the engine cannot carry it; no notifications gathered, no camera, microphone, location, security key or passkey ([Sites](sites.md#on-a-phone-or-a-tablet)) |

## Logins and keys

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| Logins from Bitwarden | your Bitwarden account: bitwarden.com, bitwarden.eu, your own server or Vaultwarden, over HTTPS | a real vault on Bitwarden's cloud, in daily use (6 October 2026); its decryption checked on Bitwarden's own test values | your own server or Vaultwarden | read only: nothing is written to your vault. Duo as a second step: not supported. On Android: no security key |
| Your accounts' passwords | your system's keyring | Linux, in daily use | Windows' Credential Manager, macOS' Keychain, Android's KeyStore | passwords never travel between your devices |
| Encrypted mail (OpenPGP) | your key, made in Sioul or imported from GnuPG | GnuPG 2.4, both ways: signed, encrypted, tampered; a YubiKey 5 holding the key (8 October 2026): renewed, signed, encrypted, opened | Thunderbird, Proton, any program that reads PGP/MIME; the Web Key Directory of their domain, keys.openpgp.org | Sioul keeps its own keys and never reads or writes GnuPG's. Keys on a security key (an OpenPGP card: YubiKey, Nitrokey): on computers, through the system's smart card service (pcscd on Linux); tried with a real key on Linux, not yet on Windows or macOS; on phones and tablets, held against them (NFC) or plugged into their USB-C port, tested against a stand-in card, not yet with a real key. Your secret keys stay on their device |

## Antivirus and scanned letters

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| Attachments checked, on Linux and macOS | ClamAV, from your system's packages or Homebrew | Linux without ClamAV: Sioul asks first, and gives the command that installs it | ClamAV, its daemon or its scanner | the Flatpak does not reach your system's ClamAV: there, Sioul asks first. No antivirus on Android |
| Attachments checked, on Windows | Microsoft Defender, or another antivirus that answers Windows' scan interface (AMSI) or its attachment service | Windows without an antivirus on, or one that gives no answer: Sioul asks first, saying the file was not checked | Windows' antivirus | built, never run on Windows yet |
| Scanned letters read | Tesseract and Poppler | Tesseract, by hand, on a French letter drawn as a picture | Linux, Windows and macOS with both installed | the Flatpak carries neither: whether it reads scans is not checked. Not on Android |

## AI agents

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| An agent on this computer | an MCP client that starts `sioul mcp` ([where `sioul` is in each package](install.md#the-command-line)); a phone or a tablet has no command line | the server on its own, in its tests and by hand | Claude Code, Claude Desktop, other MCP clients that start a program; local models through such a client | tried inside Claude Code on 10 November 2026 (its tools listed, one read); its connection tested inside Claude Desktop on Windows on 8 December 2026 |
| An agent on the Internet | — | — | — | **not supported**: ChatGPT reaches servers over the Internet only |
| The AI reading of a protected address | your Anthropic key | a stand-in of Anthropic's service | Anthropic | only for an address you protect, when you allow it ([the Porch](porch.md#a-public-address-protected)) |

How to connect one, and what it may see: [Using an AI agent](ai-agent.md).

## GitHub

| Feature | What it needs | Tested with | Expected with | Limits |
|---|---|---|---|---|
| Your issues and pull requests as tasks, through the GitHub extension | a fine-grained token, read only | the tasks' door with invented issues | github.com | not tried with GitHub itself. Nothing is written to GitHub. GitHub Enterprise Server, GitLab, Codeberg: not supported |

## Systems

| | Linux | Windows | macOS | Android |
|---|---|---|---|---|
| Package | AppImage, Flatpak, or from the sources | an installer, Windows 10 and 11 (64-bit) | a disk image, macOS 13 and later | an APK from the releases page, installed by hand (Android 9 and later, 64-bit) |
| How sure | in daily use, on Fedora | tested by GitHub each night and before each release, run by a person with the extensions | the same | in daily use on one phone (Android 16) |
| Passwords kept in | your keyring (GNOME Keyring, KWallet) | the Credential Manager | the Keychain | Android's KeyStore |
| Reminders with the window closed | yes | while Sioul runs in the tray; none once it has quit | yes | doses, the wake-up alarm and events' reminders; new mail and codes while the phone shares and keeps in step in the background |
| Mail sorted on the server | at once while you use Sioul there; else while Sioul or `sioul watch` runs, unless a phone does it | the same | the same | every quarter of an hour, and every hour at night, while the phone shares and keeps in step in the background; your computers leave it to the phone while you are away from them |
| Notifications | yes, with buttons; the time running | yes | yes | doses, the time running, the alarm, events' reminders, new mail, a code you asked for, a meal, a nap or the night coming, the end of the day |
| Attachments checked | ClamAV, when installed (not in the Flatpak) | Microsoft Defender | ClamAV, from Homebrew | no |
| Scanned letters read | Tesseract and Poppler, when installed | the same | the same, from Homebrew | no |
| Sites | inside Sioul | inside Sioul | inside Sioul | inside Sioul, without their notifications, or in your browser |
| Security keys in sites | USB keys, their PIN asked by Sioul | Windows' own dialog | USB keys not checked; no Touch ID | your browser's |
| An event's **Directions** | a `geo:` link when an app or a handler is set for them, as `xdg-mime query default x-scheme-handler/geo` names it, else OpenStreetMap's page | a `geo:` link when an app registered the `geo` protocol, else OpenStreetMap's page; not checked yet | a `geo:` link when an app is registered for it, as LaunchServices says, else Apple's maps in the browser; not checked yet | a `geo:` link, which most maps apps take; OpenStreetMap's page when none does |

On Ubuntu 24.04 and later, the AppImage runs sites without Chromium's sandbox: prefer the Flatpak there ([Install](install.md#download)). **Not supported**: iPhone and iPad.

### Moving the sharing folder on Windows {#windows-move}

While Sioul runs, in its window or in the notification area, Windows refuses to rename or move the sharing folder, or a folder that holds it, and says that a file in it is open: Sioul watches its folders to see their changes at once, and Windows allows no rename above a folder being watched. Quit Sioul first (its icon in the notification area ▸ Quit Sioul), move the folder, then start Sioul again.

### When Sioul stops: its report {#crash-report}

When Sioul stops on an error, on any system, it leaves a short report, and the next time you open it the Porch says so once: "Sioul stopped last time. The report is here: …", with **Copy the report**, which puts it whole on the clipboard for a bug report, **Open**, and a ✕. You do not need the system's event viewer or logcat.

The report holds Sioul's version, the page you were on and the step it was at, Qt's last messages and the error. It holds no message, address or name: every line is cleared of folders, addresses, links, quoted words and long numbers before it is written. Sioul keeps the five newest, 64 KB each at most, in its state folder's `log`:

| System | Folder |
| --- | --- |
| Linux | `~/.local/state/sioul/log/`; the Flatpak's, `~/.var/app/com.aurelienpierre.Sioul/.local/state/sioul/log/` |
| Windows | `%LOCALAPPDATA%\state\sioul\log` (paste it into the File Explorer's address bar) |
| macOS | `~/Library/Application Support/state/sioul/log/` |
| Android | inside the app's own storage: use **Copy the report** or **Open** on the Porch |

A window that stops answering and that you end yourself is not a stop on an error: it leaves no report. On Windows, the log file below says more.

**Why it works this way.** The field reports of 0.2.0 (7–8 December 2026) came from a Windows computer where Sioul stopped and nothing said why without the Event Viewer. A report named in Sioul itself, with the words to copy into a bug report, asks nothing more of you. Its lines are cleared before they reach the disk, rather than after, so that a report is safe to send as it is.

### When Sioul hangs or stops on Windows {#windows-log}

Sioul writes what it says about its own working to a plain text file: `%LOCALAPPDATA%\state\sioul\log\sioul.log` (paste that line into the File Explorer's address bar). It holds what Sioul could not do, the locks it waited for, the graphics it draws with, and when it started; never a message's text, a password or a key. Past a megabyte, the older lines move to `sioul.old.log` at the next start. It is written in UTF-8, marked as such: Notepad shows its accents as written; in PowerShell, read it with `Get-Content -Encoding UTF8`, or a folder named "Messages envoyés" shows as "Messages envoyÃ©s". When you report a problem, attach that file.

To say more in that file for a report, close Sioul (its icon in the notification area ▸ Quit Sioul), then start it from PowerShell with what to say:

```powershell
$env:SIOUL_STORE_COUNTS = "1"                           # each second, what reading its files took, and where
$env:QT_LOGGING_RULES = "qml.info=true;js=false;qt.scenegraph.general=true;qt.rhi.general=true"    # the window's own lines (qml:), never web pages' (js:)
& "$env:LOCALAPPDATA\Programs\Sioul\sioul-app.exe"
```

Every line goes to `sioul.log`, the window's `qml:` lines too; web pages' console lines (`js:`: sign-in pages, captured sites) stay out, as they do without these settings. Started with its error output sent to a file of your own (`2> sioul-err.txt`, or `Start-Process … -RedirectStandardError`), Sioul writes there instead of `sioul.log`, the window's lines included. A new or empty file gets the UTF-8 mark too, so Notepad and `Get-Content` show its accents as written; a file that already holds lines (`2>>`) does not: read it with `Get-Content -Encoding UTF8`.

Windows' own error reports stay on for Sioul (they hold no copy of its memory's heap). For a window that no longer answers: Task Manager ▸ Details ▸ right-click `sioul-app.exe` ▸ Create dump file, before you end it. A dump holds what Sioul held, your messages included: keep it on your computer. Each release has the programs' debug symbols beside its installer (`sioul-…-windows-symbols.zip`), which make a dump readable.

A second start of Sioul brings the open window forward and leaves, as on Linux and macOS.

## Not checked yet

Worth trying, and welcome in [GitHub issues](https://github.com/aurelienpierre/sioul/issues) once tried:

- A full sync of tasks with steps, waits and links on Fastmail, iCloud, or Baïkal set to Basic (Murena's Nextcloud is in daily use); contact categories and lists made or renamed, on any server.
- Waits changed on Android through DAVx⁵, to confirm what its code says; what Thunderbird and Apple's apps keep.
- An invitation accepted on a server that sends invitations itself (Nextcloud, Google, iCloud).
- Inviting people from a calendar on Nextcloud, and on Google: who sent the invitation, and that it came once.
- Sharing an agenda and your availability on a real Nextcloud (two users, and a second Nextcloud) and at Google, Google's public free/busy link included.
- A child's event taken: its copy at Google and on Nextcloud, and the invitation answered from Google Calendar, Outlook and Nextcloud.
- Google itself, and GitHub itself (through its extension).
- A security key in more sites (GitHub, Google), and on Windows and macOS; a call with the microphone and the camera, and changing them during a real call on Jitsi, Google Meet or Teams; a PDF a site shows.
- A site that keeps its login inside its page, such as Discord, staying logged in after Sioul quits.
- Bitwarden on your own server or Vaultwarden.
- macOS, run by a person; Windows beyond the extensions.
- Scanned letters in the Flatpak; Proton Mail Bridge; Claude Desktop on macOS.
