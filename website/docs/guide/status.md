---
description: What is built in Sioul and how far each part was tried - feature by feature, whether it is in the code being developed (main), in the latest published version (0.4.0, 10 December 2026), tried with a real service, device or AI client, or only against stand-ins, and what is not built yet.
---

# What is built, and how far it was tried {#status}

This guide describes Sioul as it is being developed (the code on `main`). The version you can download is **0.4.0, published on 10 December 2026**, from [the releases page](https://github.com/aurelienpierre/sioul/releases). On the day this page was checked, `main` held 20 commits that 0.4.0 does not have: [Since 0.4.0](#since-0-4-0) lists them. This page says, for each significant part of Sioul, where it stands:

- **In main**: in the code being developed, which this guide describes.
- **In 0.4.0**: in the latest published version. Where 0.4.0 has a part without something this guide describes, the column says what it lacks.
- **Tried for real**: run with a real service, a real account, a real device or a real AI client, and with which.
- **Stand-ins only**: tried only against programs that imitate the service, in Sioul's tests.
- **Unknown**: no trial is on record, either way.

For an AI agent, **connection tested** means that the client started `sioul mcp`, listed its tools and got an answer from one; **whole workflow tested** means that someone used it to read and prepare real work, through to the result in Sioul's window.

What each part needs from a server or another program, feature by feature: [Works with](compatibility.md). What is planned, and in what order: [the roadmap](../dev/roadmap.md). Checked against the code, the release notes of 0.4.0 and the records on 10 December 2026, at commit [`2458d282`](https://github.com/aurelienpierre/sioul/commit/2458d282) of `main`, 20 commits after 0.4.0's ([`b23ce0c5`](https://github.com/aurelienpierre/sioul/commit/b23ce0c5)): what changed after it may not be here yet. How the code is tested: [How Sioul is tested](testing.md).

## Since 0.4.0, on main only {#since-0-4-0}

These changes are on `main` and come with the next version; each is covered by Sioul's tests. Only the first was tried for real, once, on a build made before its last fixes ([Tasks, agenda, contacts and notes](#tasks-agenda)).

- **Your other addresses as guests.** A meeting can invite another address of yours, a work address from a personal calendar for instance; the invitation is answered from the address it asks, an alias included, and the meeting shows that answer as it shows anyone's ([Agenda](agenda.md#inviting-your-other-addresses)).
- **Where each agenda and task list comes from**, said in its details: your account and its server, Sioul's own on your devices, someone else's shared with you, or left by an account no longer set up; and which extension puts its sets into it. A list of tasks alone can also be removed from Agenda ⚙, and **Did not go through** shows only on the agenda whose sync failed, with its reason.
- **The health of the people you care for, by a switch of its own.** On a person's page, **Health reaches AI agents**, off until you turn it on, lets their health papers and health appointments reach the agents you opened that person to. In 0.4.0, nobody's health but yours ever reaches an agent ([Your people](contacts.md#household)).
- **Your own health reaches AI agents, unless you turn it off.** Your medicines, prescriptions, doses, meals, naps and nights, and the pharmacy and renewal errands Health makes reach the agents you connect; **Health reaches AI agents**, on your own page in Contacts, keeps them out. A dose with no answer on this device is never said not taken to an agent. A task you tag "health" yourself is your own task, named by its title in the agenda and open to agents as any other. In 0.4.0, your medicines, doses, meals and nights never reach an agent, nor the errands, nor a task tagged "health" ([Using an AI agent](ai-agent.md#choosing-what-an-agent-sees)).
- **Mail's pictures.** Every sender's site may give its icon, strangers' included (never for spam), asked of the sender's own host first, then of its main domain; in 0.4.0, only senders you let in. Rows no longer carry an address's letter: their left edge says the address.

## Systems {#systems}

| System | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Linux (AppImage, Flatpak) | yes | yes | in daily use, on one computer (Fedora) | — |
| Android 9 and later (an APK) | yes | yes | in daily use, on one phone (Android 16) | — |
| Windows 10 and 11 | yes | yes | run by a person on Windows 10 since late November 2026, with the Planity and Skolengo extensions, a Yahoo mailbox and Claude Desktop; the problems met are in [GitHub's issues](https://github.com/aurelienpierre/sioul/issues?q=is%3Aissue+Windows) | built by GitHub at each change, tested on what each change reaches, every test before each release |
| macOS 13 and later | yes | yes | not yet run by a person | built by GitHub at each change, tested on what each change reaches, every test before each release |
| iPhone and iPad | no | no | — | — |

On a phone, some parts of Sioul are missing or different: sites gather no notifications and get no camera, microphone or security key, scanned letters are not read, attachments are not checked by an antivirus, Bitwarden cannot be unlocked with a security key, and what Sioul keeps is sealed on the phone's disk only when you choose it. Each limit, system by system: [Platform limits](compatibility.md#platform-limits).

## Mail and the Porch {#mail}

| Part | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Mail by IMAP and SMTP, the [Porch](porch.md), each sender checked | yes | yes | a mailbox at Murena, in daily use since 4 October 2026 | GreenMail, a test server |
| Gmail and Google Workspace (app password, or signing in with Google with a key of your own) | yes | yes | a Gmail mailbox with an app password, in daily use; never signed in with Google | signing in with Google |
| Outlook.com and Microsoft 365, signed in on Microsoft's page | yes | yes | no | its sign-in, IMAP and SMTP |
| Yahoo Mail, with an app password | yes | yes | a Yahoo mailbox on Windows, December 2026, until Yahoo refused its app password and offered no new one ([issue 7](https://github.com/aurelienpierre/sioul/issues/7)) | its servers and its refusals |
| Proton Mail through its Bridge | not supported | — | no | no |
| [Your own spam filter](mail.md#your-own-spam-filter), trained on a computer | yes | yes | measured on a real mailbox | invented mail in the tests |
| The same filter trained on a phone or a tablet | yes | yes | unknown: whether it ran on a phone is not on record | the tests |
| [Encrypted mail](mail.md#signing-and-encrypting) (OpenPGP) | yes | yes | GnuPG 2.4, both ways | — |
| OpenPGP key on a security key, on a computer | yes | yes | a YubiKey 5 on Linux (8 October 2026); not on Windows or macOS | — |
| OpenPGP key on a security key, on a phone (NFC or USB-C) | yes | yes | no | a stand-in card |
| Attachments checked by the antivirus | yes | yes | Linux, with and without ClamAV; never run on Windows | — |
| [Paper letters](papers.md) read from their scans (OCR) | yes, on computers | yes | Tesseract, by hand, on a French letter | — |

## Tasks, agenda, contacts and notes {#tasks-agenda}

| Part | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Tasks](tasks.md) and the plan, with steps, waits and ties, on CalDAV | yes | yes | Murena (Nextcloud), in daily use since 4 October 2026 | Radicale |
| [Agenda](agenda.md): events on CalDAV, time kept around them | yes | yes | Murena (Nextcloud), in daily use since 4 October 2026 | Radicale |
| A calendar subscribed by its address (a school's, holidays) | yes | yes | no real address yet | redirects, refusals, Moodle's answers |
| Inviting people, sharing an agenda and your availability, a child's events | yes | yes, without inviting your other addresses | one meeting from a Nextcloud calendar (Murena) to three addresses at two other providers (10 December 2026): the server told each guest, each invitation arrived in an inbox and showed in Sioul as one, and each answer left from its guest's address; the answers' way back into the organiser's copy was not checked. Sharing an agenda and your availability: no | stand-ins of servers |
| Agendas at a glance, in one table | yes | yes, without where each comes from | in use on one computer (December 2026) | — |
| Google calendars, contacts and Tasks | yes | yes | no | Google's Calendar API and Google Tasks |
| [Contacts](contacts.md) on CardDAV, and the map | yes | yes | Murena (Nextcloud), in daily use | Radicale |
| [Notes](notes.md), beside Obsidian and Nextcloud Notes | yes | yes | in daily use on a computer and a phone | files written as each program writes them |
| A note's checklist ticked while it is read | yes | yes | unknown | — |

## Your time, your devices, your attention {#attention}

| Part | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Hours](hours.md): work, your admin, leisure, meals, sleep | yes | yes | in daily use | — |
| [What reaches you](notifications.md), said in sentences, with a list of exceptions | yes | yes | unknown | — |
| [Do not disturb](notifications.md#do-not-disturb-on-every-device) on every device | yes | yes | from a computer to an Android phone (7 and 8 October 2026) | — |
| Do-not-disturb by its reasons, and series paused on holidays, kept as rules alike on every device | yes | yes | unknown | the tests |
| [Free time and Pause](pauses.md) | yes | yes | unknown; the phone's Pause tile never tried | — |
| [Calls](calls.md) screened on an Android phone | yes | yes | not yet on a phone | Java checks on a computer |
| Other apps' notifications held on an Android phone | yes | yes | on a phone (8 October 2026) | — |
| [Texts](texts.md) read on a computer | yes | yes | unknown | — |
| A text answered or a picture message sent from a computer, through the phone | yes | yes | never | — |
| A morning alarm that rings on one device only | yes | yes | unknown | — |
| [Sharing between your devices](sharing.md), through a folder your sync app carries | yes | yes | between a computer and a phone, in daily use; Murena's eDrive on a phone | a simulator of sync apps |
| Sharing kept in step with a Nextcloud by Sioul itself | yes | yes | not on a real server | the tests |
| What Sioul keeps on a computer, sealed on its disk | yes | yes | in daily use on one Linux computer since 28 November 2026 | — |
| The same on a phone or a tablet, when you choose it | yes | yes | not yet in use on a phone | a bench shaped like a phone's, in the tests |

## Money, work and papers {#money}

| Part | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Budgets](budgets.md), bank accounts and your bank's exports | yes | yes | unknown | the tests |
| [Projects, time and invoices](time.md), with Factur-X | yes | yes | unknown | each country's invoices checked by an outside validator (Mustang) in the tests |
| Clients as things of their own, sealed on a computer's disk | yes | yes | unknown | — |
| [Papers](papers.md), and their renewals | yes | yes | unknown | — |
| [Supplies](supplies.md), and tasks made from a shop's mail | yes | yes | unknown | — |
| A supply's items (each lot or box that came in), its code read from an image or a phone's camera | yes | yes | unknown | the tests |

## Rules {#rules}

| Part | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Rules](rules.md): one table of "when this happens, do that", starting from messages, calls, texts, tasks, appointments, notes, contacts, papers, letters, contracts, sites, money movements, invoices, supplies, the clock, bookmarks and projects | yes | yes (in 0.1.0, each place had its own) | unknown: 0.4.0's rules run on one Linux computer since 10 December 2026, with no trial on record | the tests |
| [Rules acting on a message on its server](rules.md#on-the-server): move, archive, spam, mark read, flag, keyword, trash | yes | yes | no trial on record; on that computer, Mail's filters stay filters until every device that shares the rules runs 0.4.0 | the tests |
| [An automatic reply](rules.md#on-the-server) (RFC 3834), off until you turn it on | yes | yes | no | the tests |
| An AI agent's rules: saved off, within projects open to agents, never changing what reaches you | yes | yes | no | the MCP server's tests |

## Sites, logins and agents {#sites}

| Part | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Sites](sites.md) on a computer, logged in once | yes | yes | Proton Mail's web app, in use | a test page that keeps its login |
| Calls and security keys inside sites | yes | yes | no | sharing a screen, on a test page |
| Sites on a phone, in a screen of Sioul's own or in your browser | yes | yes | unknown | — |
| Logins from Bitwarden, on a computer | yes | yes | a real vault, in daily use (6 October 2026) | Bitwarden's own test values |
| Bitwarden unlocked with a security key on a phone | no | no | — | — |
| [Bookmarks](bookmarks.md), pages and lists captured, on a computer | yes | yes | unknown | the tests |
| [An AI agent](ai-agent.md) (`sioul mcp`) inside Claude Code, on Linux | yes | yes | connection tested (10 November 2026); whole workflow: in daily use since, on one Linux computer. That a closed project leaves nothing in any answer, and that codes and account numbers stay masked, was never checked as a trial on real data | the MCP server's tests |
| The same inside Claude Desktop on Windows | yes | yes | connection tested (8 December 2026: its tools listed, a read-only tool answered). A session that set Sioul up through it found settings an agent could not change ([issue 3](https://github.com/aurelienpierre/sioul/issues/3), tools added in 0.2.6); whole workflow since: not tested | — |
| The same inside Claude Desktop on macOS, or another MCP client | yes | yes | not tried | — |
| [GitHub](for-developers.md)'s issues and pull requests as tasks, through its extension | yes | yes | not with GitHub itself; the extension not yet offered in the list | a GitHub in memory, with the extension's real file |

## Extensions {#extensions}

Extensions are independent and unofficial: neither Planity nor any school platform makes, endorses or supports them, and a change on the service's side can stop one. [Extensions](settings.md#extensions)

| Part | In main | In 0.4.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Extensions, offered by a list trusted by its origin, the extensions' repository on GitHub (signed by hand until December 2026) | yes | yes | the signed list read and checked, on a computer and a phone; the list by its origin: unknown | the origin, redirects, hashes and serials against a stand-in of the web |
| Planity appointments and clients (Planity 0.2.5) | yes | yes | a real Planity Pro account, on Linux, Windows and Android, daily since 26 November 2026; Planity 0.2.5 on the phone since 8 December 2026 | recorded answers |
| A Planity appointment tied to its client's card | yes | yes | unknown | — |
| Skolengo timetable (since Skolengo 0.1.0) | yes | yes | a real school platform, on Android and Windows, December 2026, no problem reported | recorded answers |
| Skolengo's whole school year and its holidays, cancelled events kept (Skolengo 0.2.0) | yes | yes | unknown | recorded answers, and the Ministry's real answers for two académies |

## Not built {#not-built}

Among what people ask for most, not in main yet: quotes, bank statements read from their PDF files, currency conversion, France's accounting reports, electronic invoices sent through an approved platform (needed in France before September 2027), sending mail later, exporting `.ics` files, changing the title or place of one time of a repeating event, a contact's photo changed in Sioul, Microsoft's calendars and contacts, filing a site's page into a project, a task split into steps by AI, the AI companion, iPhone and iPad. Each with its reasons: [the roadmap](../dev/roadmap.md).
