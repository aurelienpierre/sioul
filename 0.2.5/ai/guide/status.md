
# What is built, and how far it was tried {#status}

This guide describes Sioul as it is being developed (the code on `main`). The version you can download is older: **0.1.0, published on 23 November 2026**, from [the releases page](https://github.com/aurelienpierre/sioul/releases). This page says, for each significant part of Sioul, where it stands:

- **In main**: in the code being developed, which this guide describes.
- **In 0.1.0**: in the latest published version. "Earlier form" means 0.1.0 has the part, but not as this guide describes it.
- **Tried for real**: run with a real service, a real account or a real device, and with which.
- **Stand-ins only**: tried only against programs that imitate the service, in Sioul's tests.
- **Unknown**: no trial is on record, either way.

What each part needs from a server or another program, feature by feature: [Works with](compatibility.md). What is planned, and in what order: [the roadmap](../dev/roadmap.md). Checked against the code and the records on 5 December 2026, at commit [`86ef1ac6`](https://github.com/aurelienpierre/sioul/commit/86ef1ac65167) of `main`: what changed after it may not be here yet. How the code is tested: [How Sioul is tested](testing.md).

## Systems {#systems}

| System | In main | In 0.1.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Linux (AppImage, Flatpak) | yes | yes | in daily use, on one computer (Fedora) | — |
| Android 9 and later (an APK) | yes | yes | in daily use, on one phone (Android 16) | — |
| Windows 10 and 11 | yes | yes | run by a person since late November 2026, with the Planity and Skolengo extensions | built and tested by GitHub at each change |
| macOS 13 and later | yes | yes | not yet run by a person | built and tested by GitHub at each change |
| iPhone and iPad | no | no | — | — |

On a phone, some parts of Sioul are missing or different: sites gather no notifications and get no camera, microphone or security key, scanned letters are not read, attachments are not checked by an antivirus, Bitwarden cannot be unlocked with a security key, and what Sioul keeps is sealed on the phone's disk only when you choose it. Each limit, system by system: [Platform limits](compatibility.md#platform-limits).

## Mail and the Porch {#mail}

| Part | In main | In 0.1.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Mail by IMAP and SMTP, the [Porch](porch.md), each sender checked | yes | yes | a mailbox at Murena, in daily use since 4 October 2026 | GreenMail, a test server |
| Gmail and Google Workspace (app password, or signing in with Google with a key of your own) | yes | yes | Gmail's server reached by hand; not signed in with Google | signing in with Google |
| Outlook.com and Microsoft 365, signed in on Microsoft's page | yes | yes | no | its sign-in, IMAP and SMTP |
| Yahoo Mail, with an app password | yes | yes | no | its servers and its refusals |
| Proton Mail through its Bridge | not supported | — | no | no |
| [Your own spam filter](mail.md#your-own-spam-filter), trained on a computer | yes | yes | measured on a real mailbox | invented mail in the tests |
| The same filter trained on a phone or a tablet | yes | yes | unknown: whether it ran on a phone is not on record | the tests |
| [Encrypted mail](mail.md#signing-and-encrypting) (OpenPGP) | yes | yes | GnuPG 2.4, both ways | — |
| OpenPGP key on a security key, on a computer | yes | yes | a YubiKey 5 on Linux (8 October 2026); not on Windows or macOS | — |
| OpenPGP key on a security key, on a phone (NFC or USB-C) | yes | yes | no | a stand-in card |
| Attachments checked by the antivirus | yes | yes | Linux, with and without ClamAV; never run on Windows | — |
| [Paper letters](papers.md) read from their scans (OCR) | yes, on computers | yes | Tesseract, by hand, on a French letter | — |

## Tasks, agenda, contacts and notes {#tasks-agenda}

| Part | In main | In 0.1.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Tasks](tasks.md) and the plan, with steps, waits and ties, on CalDAV | yes | yes | Murena (Nextcloud), in daily use since 4 October 2026 | Radicale |
| [Agenda](agenda.md): events on CalDAV, time kept around them | yes | yes | Murena (Nextcloud), in daily use since 4 October 2026 | Radicale |
| A calendar subscribed by its address (a school's, holidays) | yes | yes | no real address yet | redirects, refusals, Moodle's answers |
| Inviting people, sharing an agenda and your availability, a child's events | yes | yes, in an earlier form | no | stand-ins of servers |
| Agendas at a glance, in one table | yes | no | unknown | — |
| Google calendars, contacts and Tasks | yes | yes | no | Google's Calendar API and Google Tasks |
| [Contacts](contacts.md) on CardDAV, and the map | yes | yes | Murena (Nextcloud), in daily use | Radicale |
| [Notes](notes.md), beside Obsidian and Nextcloud Notes | yes | yes | in daily use on a computer and a phone | files written as each program writes them |
| A note's checklist ticked while it is read | yes | no | unknown | — |

## Your time, your devices, your attention {#attention}

| Part | In main | In 0.1.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Hours](hours.md): work, your admin, leisure, meals, sleep | yes | yes | in daily use | — |
| [What reaches you](notifications.md), said in sentences, with a list of exceptions | yes | yes, in an earlier form | unknown | — |
| [Do not disturb](notifications.md#do-not-disturb-on-every-device) on every device | yes | yes | from a computer to an Android phone (7 and 8 October 2026) | — |
| [Free time and Pause](pauses.md) | yes | yes | unknown; the phone's Pause tile never tried | — |
| [Calls](calls.md) screened on an Android phone | yes | yes | not yet on a phone | Java checks on a computer |
| Other apps' notifications held on an Android phone | yes | yes | on a phone (8 October 2026) | — |
| [Texts](texts.md) read on a computer | yes | yes | unknown | — |
| A text answered or a picture message sent from a computer, through the phone | yes | yes | never | — |
| A morning alarm that rings on one device only | yes | no | unknown | — |
| [Sharing between your devices](sharing.md), through a folder your sync app carries | yes | yes | between a computer and a phone, in daily use; Murena's eDrive on a phone | a simulator of sync apps |
| Sharing kept in step with a Nextcloud by Sioul itself | yes | yes | not on a real server | the tests |
| What Sioul keeps on a computer, sealed on its disk | yes | no | in daily use on one Linux computer since 28 November 2026 | — |
| The same on a phone or a tablet, when you choose it | yes | no | not yet in use on a phone | a bench shaped like a phone's, in the tests |

## Money, work and papers {#money}

| Part | In main | In 0.1.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Budgets](budgets.md), bank accounts and your bank's exports | yes | yes | unknown | the tests |
| [Projects, time and invoices](time.md), with Factur-X | yes | yes | unknown | each country's invoices checked by an outside validator (Mustang) in the tests |
| Clients as things of their own, sealed on a computer's disk | yes | no | unknown | — |
| [Papers](papers.md), and their renewals | yes | yes | unknown | — |
| [Supplies](supplies.md), and tasks made from a shop's mail | yes | yes | unknown | — |
| A supply's items (each lot or box that came in), its code read from an image or a phone's camera | yes | no | unknown | the tests |
| [Rules](rules.md): one list of "when this happens, do that" | yes | no (each place had its own) | unknown | — |

## Sites, logins and agents {#sites}

| Part | In main | In 0.1.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Sites](sites.md) on a computer, logged in once | yes | yes | Proton Mail's web app, in use | a test page that keeps its login |
| Calls and security keys inside sites | yes | yes | no | sharing a screen, on a test page |
| Sites on a phone, in a screen of Sioul's own or in your browser | yes | yes | unknown | — |
| Logins from Bitwarden, on a computer | yes | yes | a real vault, in daily use (6 October 2026) | Bitwarden's own test values |
| Bitwarden unlocked with a security key on a phone | no | no | — | — |
| [Bookmarks](bookmarks.md), pages and lists captured, on a computer | yes | no | unknown | the tests |
| [An AI agent](ai-agent.md) (`sioul mcp`) | yes | yes | inside Claude Code (10 November 2026); not yet inside Claude Desktop | — |
| [GitHub](for-developers.md)'s issues and pull requests as tasks, through its extension | yes | earlier form (a connector built into Sioul) | not with GitHub itself; the extension not yet offered in the list | a GitHub in memory, with the extension's real file |

## Extensions {#extensions}

Extensions are independent and unofficial: neither Planity nor any school platform makes, endorses or supports them, and a change on the service's side can stop one. [Extensions](settings.md#extensions)

| Part | In main | In 0.1.0 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Extensions, offered by a list trusted by its origin, the extensions' repository on GitHub (signed by hand until December 2026) | yes | the signed list | the signed list read and checked, on a computer and a phone; the list by its origin: unknown | the origin, redirects, hashes and serials against a stand-in of the web |
| Planity appointments and clients (Planity 0.2.1) | yes | yes (Planity 0.2.0) | a real Planity Pro account, on Linux, Windows and Android, daily since 26 November 2026, no problem reported | recorded answers |
| A Planity appointment tied to its client's card | yes | no | unknown | — |
| Skolengo timetable (Skolengo 0.1.0) | yes | yes | a real school platform, on Android and Windows, December 2026, no problem reported | recorded answers |
| Skolengo's whole school year and its holidays, cancelled events kept (Skolengo 0.2.0) | yes | no | unknown | recorded answers, and the Ministry's real answers for two académies |

## Not built {#not-built}

Among what people ask for most, not in main yet: quotes, bank statements read from their PDF files, currency conversion, France's accounting reports, electronic invoices sent through an approved platform (needed in France before September 2027), sending mail later, exporting `.ics` files, changing one time of a repeating event, a contact's photo changed in Sioul, Microsoft's calendars and contacts, filing a site's page into a project, a task split into steps by AI, the AI companion, iPhone and iPad. Each with its reasons: [the roadmap](../dev/roadmap.md).
