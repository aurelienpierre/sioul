---
title: Privacy policy
description: Sioul's privacy policy - Sioul runs on your device and has no server; what it reads and writes in your Google account and your Microsoft, Yahoo or AOL mailbox, where it is kept, what is shared and how to take the access back.
---

# Privacy policy

*Last updated on 29 December 2026 (2026-12-29).*

Sioul is a free and open-source application for phones, tablets and computers, published by Aurélien Pierre under the GPL-3.0-or-later licence. This policy says what Sioul does with your data, and in particular with the data it receives from Google when you sign in with a Google account, and from Microsoft when you sign in with a Microsoft account for your mail.

## In short

- **Sioul runs on your device. There is no Sioul server.**
- Your data stays on your device and in your own accounts: your mail provider, your calendar server, your Google account, your Microsoft account.
- Nothing is sent to the developer of Sioul. Nothing is sold, nothing is used for advertising, nothing is used to build profiles.
- Data leaves your device only to the services you add, and to the few others described below: to find your servers, to check who sent your mail, or for a feature you choose.

Anyone can read Sioul's source code, to check what this policy says: [github.com/aurelienpierre/sioul](https://github.com/aurelienpierre/sioul).

## Who is responsible

Sioul is made and published by Aurélien Pierre. Since Sioul has no server, its developer never receives, stores or sees your data. Questions about this policy: see [Contact](#contact).

## How Sioul works

Sioul connects, from your device, to the services you add to it: your mail provider (IMAP and SMTP), your calendar and contacts server (CalDAV and CardDAV), Google, Microsoft. It keeps a copy of what it fetches in files in your own user folders, so that it can work without waiting for the network. These files are in open formats, which other programs open too; what is Sioul's own, and the few exceptions: [Your admin stays usable without Sioul](guide/without-sioul.md). Passwords and access tokens go to your system's keyring (the Secret Service on Linux, the Credential Manager on Windows, the Keychain on macOS; on a phone or a tablet, encrypted with a key that Android's KeyStore keeps), never into a plain file.

Joining your other devices through your Nextcloud's own sign-in (Murena's included: [Sharing](guide/sharing.md#a-new-device-through-your-nextclouds-sign-in)), you sign in on that server's page, in your browser; Sioul never sees your password. The server then gives Sioul an app password of its own, which Sioul keeps in your keyring (for the sharing, and for your contacts and calendars there when they use it), sends to that server only, over HTTPS, and to no one else. Your Nextcloud lists it among its devices and sessions, as "Sioul" and your system's name, where you can revoke it; Sioul gives it back to the server itself when you cancel after signing in, or stop sharing (unless your contacts and calendars use it).

## Google calendars, contacts and tasks

When you add a Google account in Sioul (Accounts ▸ Add an account ▸ Google calendars, contacts and tasks), you sign in on Google's own page, in your browser. Google then asks your permission for these scopes:

| Scope | What Sioul does with it |
|---|---|
| `openid`, `email` | Reads the address of the Google account you signed in with, to check that it is the one you gave. Nothing else. |
| `https://www.googleapis.com/auth/calendar` | Reads your calendars and their events, through Google's CalDAV interface, to show them in Sioul's agenda. Writes the events you create, change or delete in Sioul. |
| `https://www.googleapis.com/auth/carddav` | Reads your contacts, through Google's CardDAV interface, to show them in Sioul's contacts. Writes the contacts you create, change, move or delete in Sioul. |
| `https://www.googleapis.com/auth/tasks` | Reads the task lists and tasks of the account you signed in with, through the Google Tasks API, to show them in Sioul's tasks and plan. Writes the tasks and task lists you create, change, complete, move or delete in Sioul. |

If you untick tasks on Google's page, Sioul leaves tasks out, and the rest works.

Signing in with Google for your calendars, contacts and tasks gives Sioul no access to your Gmail, and Sioul's own key never asks for it. If you read Gmail in Sioul, it is added as a mail account of its own, in one of two ways. With an app password you make yourself, as with any mail program. Or, only with a Google key of your own (your own Google Cloud project), by signing in with Google for the mail itself: Google then asks your permission for the scope `https://mail.google.com/`, which Sioul uses to read that mailbox over IMAP and to send the messages you send over SMTP, as any mail program does. That mail is kept on your device as any account's mail is; its sign-in has a keyring entry of its own, apart from the calendars'; and removing the account gives the access back to Google (unless your calendars use the same key, since Google would end their access too: Sioul then only forgets it).

### How Google data is used

Only to show your calendars, contacts and tasks in Sioul, on your device, and to write back to your Google account the changes you make there, when you make them. Within Sioul, this data serves the features you see: the agenda, the contacts, the tasks and the plan of your days, reminders before events and dates, and the ties you make between your things.

Google data is not used for advertising, not sold, not used to build profiles, and not used to develop, improve or train artificial intelligence or machine-learning models. Nobody working on Sioul can read it: it never reaches them.

### Where Google data is kept

- **On your device**: one file per event, task and contact, in Sioul's data folder (on Linux, `~/.local/share/sioul/calendars/` and `~/.local/share/sioul/contacts/`, in a folder named after the account).
- **In your own Google account**, where it already is.
- **The sign-in**: the refresh token Google gives, with the client's identifier, as one entry in your system's keyring. The access token stays in memory only, for an hour at most.

Nothing is kept on any server of the developer: there is none.

### Sharing of Google data

Sioul does not send data received from Google APIs to its developer, or to any third party. That data leaves your device only in these cases, each chosen by you:

1. **Back to Google**, when you change something in Sioul.
2. **When you send something yourself**: an e-mail is sent only when you press Send. When you write to the guests of an event, their addresses come from the event.
3. **To OpenStreetMap's geocoder**, only once you allow it (**Place them**, on the Contacts page's map, or **Place contacts on the map** in its settings): your contacts' postal addresses, Google contacts' included, are sent once each to OpenStreetMap's Nominatim service (or the map's search service you chose instead in the Contacts settings), to find where they are on the map; an address it does not find is then sent once to the Base Adresse Nationale (when your region is France) and to Photon (komoot). Nothing else is sent with them.
4. **To the administration's directory and OpenStreetMap**, only when you press **Look up** on a card's **Opening hours**: the name of that office and where it is, as the dialog shows them, once, to look its opening hours up (the administration's directory, service-public.gouv.fr, only for an office in France; OpenStreetMap, or the map's search service you chose instead). The lookup is offered only on a card that says it is an organisation's or that already holds opening hours: a person's card offers none, and a person's name is never sent. **By itself**, while **Look public services' hours up by themselves** is on (the Contacts settings, on unless you turn it off): when a card, an appointment, a call or an outing names a public service in France, the administration's directory alone receives the type of that service ("mairie", "caf") and the official code of its commune, found on your device; with "the CAF" and no town, your own commune's code. Never your words, a title or a name, and never Google's data itself.
5. **To your other devices**, only if you turn on [sharing between your devices](guide/sharing.md): what Sioul keeps on this device about your things (for example, which note is tied to which task, or the time noted on a task) travels through a folder of your own sync service, encrypted on your device with your passphrase; that service cannot read it. Your Google events, contacts and tasks themselves travel only by Google.
6. **To an AI agent you connect yourself**, only if you do (see [Using an AI agent](guide/ai-agent.md)): an agent such as Claude Code or Claude Desktop, connected to Sioul on one of your computers, can read what you open to it: the projects you open (each is closed to agents until you open it) and, if you open them, the things in no project, your phone's messages and calls, papers, your texts only if you allow them, Google calendars, contacts and tasks included; the company behind its model receives what it reads, under your own agreement with that company. What it may change or do is given apart: it changes or deletes only what you opened to it, when you ask, with **Undo** in Sioul's window; and what reaches other people or cannot be brought back (turning on a rule or an automatic reply, leaving a mailing list, changing how your availability is shared, deleting for good a message already in the trash) each needs a permission of its own, off until you turn it on. Sioul never connects an agent by itself.

Sioul's use and transfer of information received from Google APIs adheres to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.

### Taking the access back

- **In Sioul**: Accounts ▸ Your accounts, on the Google account's card, **Remove**. Sioul gives the access back to Google (it revokes the token) and empties its keyring entry.
- **At Google**: [myaccount.google.com/permissions](https://myaccount.google.com/permissions), where you can remove Sioul's access at any time.

Removing the account leaves your Google account itself as it is. The copies already on your device stay in Sioul's data folder until you delete them: on Linux, the folders named after the account in `~/.local/share/sioul/calendars/` and `~/.local/share/sioul/contacts/`.

If you use a Google key of your own (your own Google Cloud project, as Sioul allows), all of the above holds the same: the data travels only between your device and Google. Such a key also lets you sign in to Gmail through Google ([above](#google-calendars-contacts-and-tasks)).

## Microsoft mail

When you add an Outlook.com, Hotmail, Live, MSN or Microsoft 365 address in Sioul (Accounts ▸ Add an account ▸ Add a mail account), you sign in on Microsoft's own page, in your browser: Microsoft takes no password from mail programs. Microsoft then asks your permission for these scopes:

| Scope | What Sioul does with it |
|---|---|
| `https://outlook.office.com/IMAP.AccessAsUser.All` | Reads your mailbox over IMAP, as any mail program does: fetches your mail onto your device, and does on the server what you do in Sioul (archive, delete, move, mark as read), when you do it. |
| `https://outlook.office.com/SMTP.Send` | Sends the messages you send, over SMTP, when you press Send. |
| `offline_access` | Keeps you signed in: Microsoft gives a refresh token, so that Sioul fetches your mail without asking you to sign in each time. |
| `openid`, `email`, `profile` | Reads which account you signed in with, and whether it is a personal account or a work or school one, to check that the mailbox opens with it and to choose its sending server. Nothing else. |

Sioul asks nothing more: not your calendars, not your contacts, not your files.

### How Microsoft data is used

Only to show your mail in Sioul, on your device, and to do on your mailbox what you do in Sioul, when you do it. Within Sioul, it serves the features you see: the Porch, the checks of who sent each message, reminders, the ties you make between your things, and the spam filter you train yourself. Microsoft data is not used for advertising, not sold, not used to build profiles, and not used to develop, improve or train any general artificial-intelligence or machine-learning model. The one thing that learns from it is your own spam filter, with the model of your mail's topics trained beside it, on each of your devices, and only from the personal Microsoft addresses you named on that device by pressing **Train now** (below); what it learns serves you alone. Nobody working on Sioul can read it: it never reaches them.

### Where Microsoft data is kept

- **On your device**: your mail, as any account's, in Sioul's data folder (on Linux, `~/.local/share/sioul/mail/`, in a folder named after the account).
- **In your own Microsoft mailbox**, where it already is.
- **The sign-in**: the refresh token Microsoft gives, with the application's identifier and your account's directory, in your system's keyring only, split over a few entries when it is too long for one. Microsoft gives a new refresh token each time one is used: Sioul keeps the newest in place of the one before. The access token stays in memory only, about an hour.

Nothing is kept on any server of the developer: there is none.

### Sharing of Microsoft data

Sioul does not send data received from Microsoft to its developer, or to any third party. That data leaves your device only in these cases, each chosen by you:

1. **Back to Microsoft**, when you act on your mail, and when you send a message.
2. **To your other devices**, only if you turn on [sharing between your devices](guide/sharing.md): what Sioul keeps about your things, encrypted on your device with your passphrase, and, from your own spam filter, what you said is spam or not and, for a device that does not learn itself, its table (below, [Other data](#other-data)). Each device fetches the mail itself from Microsoft.
3. **To Anthropic, through the AI shield**, only for a personal Microsoft address you protect against harassment, and only once you turn on **Let the AI read it first** and give your own key for Anthropic's API (below, [Other data](#other-data)). **Never for a work or school Microsoft address**: its mail is its organisation's too, and Microsoft's terms ask the organisation's consent before it goes to another company; Sioul does not offer it there, whatever its settings say.
4. **To an AI agent you connect yourself**, only if you do: a personal Microsoft address's mail as any other's, as far as you open it to the agent. **A work or school Microsoft address's mail is kept from agents** until you open it in Settings ▸ AI agents, which you should do only if your organisation allows it.

Your own spam filter, on each of your devices, learns from the mail of a personal Microsoft address only once you have pressed **Train now** on that device with that address named under it: that press is your consent, for each address named. Sioul keeps, on that device, the list of the addresses named at your last press there, never shared, and the filter's later downloads and trainings on that device, by itself once a week or for an AI agent you connect, learn from no Microsoft address outside that list. It never learns from a work or school Microsoft address. What it keeps stays on that device (below, [Other data](#other-data)).

Sioul's use of the Microsoft APIs adheres to the [Microsoft APIs Terms of Use](https://learn.microsoft.com/en-us/legal/microsoft-apis/terms-of-use): it syncs your mail with your device, and does no more with it than what you choose, as this policy says. Microsoft's own processing of your data is described in the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement); this policy is no less protective.

### Taking Microsoft's access back

- **In Sioul**: Accounts ▸ Your accounts, on the address's card, **Remove**. Sioul forgets its sign-in on this device, and asks whether to delete the mail it keeps on this device for that account: yes, unless you untick it (its mail folder, what the AI shield kept of it, what the spam filter keeps of it).
- **At Microsoft**: Microsoft offers apps no way to give an access back, so Sioul stays among the apps you allowed until you remove it there: for a personal account, [account.live.com/consent/Manage](https://account.live.com/consent/Manage); for a work or school account, [myapps.microsoft.com](https://myapps.microsoft.com), or your organisation's administrator. A password changed or reset usually ends Sioul's access too.

Removing the account leaves your mailbox at Microsoft as it is.

## Yahoo and AOL mail

A Yahoo or AOL address added with an app password is a mail account like any other ([The window and signing in](guide/first-steps.md#yahoo-mail)). This section is about the other way: signing in on Yahoo's own page, in your browser, through Sioul's application at Yahoo. Yahoo gives that sign-in only to the applications it has reviewed, and Sioul offers it only once Yahoo has approved Sioul's. Yahoo then asks your permission for one scope:

| Scope | What Sioul does with it |
|---|---|
| `mail-w` | Reads your mailbox over IMAP, as any mail program does: fetches your mail onto your device, and does on the server what you do in Sioul (archive, delete, move, mark as read), when you do it. Sends the messages you send, over SMTP, when you press Send. |

Sioul asks nothing more: not your calendars, not your contacts, not your profile.

### How Yahoo data is used

Only to show your mail in Sioul, on your device, and to do on your mailbox what you do in Sioul, when you do it. Within Sioul, it serves the features you see: the Porch, the checks of who sent each message, reminders, the ties you make between your things, and the spam filter you train yourself on your own devices (below, [Other data](#other-data)), whose learning serves you alone. Yahoo data is not used for advertising, not sold or transferred, not used to build profiles or to track what you do, and not used to develop, improve or train any general artificial-intelligence or machine-learning model. Nobody working on Sioul can read it: it never reaches them.

### Where Yahoo data is kept

- **On your device**: your mail, as any account's, in Sioul's data folder (on Linux, `~/.local/share/sioul/mail/`, in a folder named after the account).
- **In your own Yahoo or AOL mailbox**, where it already is.
- **The sign-in**: the refresh token Yahoo gives, in your system's keyring only. When Yahoo gives a new refresh token, Sioul keeps it in place of the one before. The access token stays in memory only, an hour at most.

Nothing is kept on any server of the developer: there is none.

### Sharing of Yahoo data

Sioul does not send data received from Yahoo to its developer, or to any third party. That data leaves your device only in these cases, each chosen by you:

1. **Back to Yahoo**, when you act on your mail, and when you send a message.
2. **To your other devices**, only if you turn on [sharing between your devices](guide/sharing.md): what Sioul keeps about your things, encrypted on your device with your passphrase, and, from your own spam filter, what you said is spam or not and, for a device that does not learn itself, its table (below, [Other data](#other-data)). Each device fetches the mail itself from Yahoo.
3. **To an AI agent you connect yourself**, only once you open that address to agents in Settings ▸ AI agents: until then its mail is kept from them, whatever its projects. Yahoo does not let applications share its users' data with third parties, and the company behind an agent's model receives what the agent reads.

**Never to Anthropic through the AI shield**: Sioul does not offer it for these addresses, whatever their settings say.

### Taking Yahoo's access back

- **In Sioul**: Accounts ▸ Your accounts, on the address's card, **Remove**. Sioul gives the access back to Yahoo (it revokes the token), forgets its sign-in on this device, and asks whether to delete the mail it keeps on this device for that account: yes, unless you untick it.
- **At Yahoo or AOL**: in your account's settings, where you can remove Sioul's access at any time.

Removing the account leaves your mailbox at Yahoo or AOL as it is.

## Other data

Sioul reads and keeps your mail, calendars, contacts, tasks, notes, budgets, papers and the other things you give it, on your device, as described above. Besides your own providers, it reaches other services only to find your servers, to check who sent your mail, or for a feature you choose:

- **Finding your mail server**, when you add an account, when the Accounts page looks at what an address's server offers, and at the first message an account sends without a sending server kept: your provider's own settings page receives your address; Thunderbird's list of providers receives your address's domain, then the names of the servers that receive its mail, never your address nor another of your domains; a server named in your domain's records, or guessed from its name, receives an encrypted handshake, to check its certificate, and, when the Accounts page looks, a request for its calendars' address and its Nextcloud status, with nothing of yours.
- **Your system's DNS**: the domains of your mail's senders, to check each message as it arrives (and as your spam filter's training reads it); your own domain's mail servers and records, to find your server.
- **Leaving a mailing list**, only when you choose **Unsubscribe**, when you say **Spam** on a message from a proven sender while that switch is on in the Mail page's ⚙, or when you choose to leave the lists of the mail you called spam: the list's own unsubscribe address receives a one-click request, with nothing of yours but what the list wrote in it, or a short message from your address.
- **Weather**, if you choose a place: Open-Meteo receives that place's coordinates, rounded to two decimals, at most every half hour, or the name of a town you search; while the air quality is shown, its air quality service receives the same coordinates, in the same round.
- **The map of your contacts**, if you allow it: OpenStreetMap's geocoder receives their postal addresses, once each, and an address it does not find goes once to the Base Adresse Nationale (when your region is France), then to Photon (komoot); map images come from OpenStreetMap, or from the source you chose.
- **An office's opening hours**, when you press **Look up** on its card: the administration's directory (service-public.gouv.fr, for an office in France) and OpenStreetMap's Nominatim receive the office's name and where it is, as the dialog shows them, once each, with Sioul's name and version, and Nominatim the window's language. Offered only on a card that says it is an organisation's or already holds opening hours: never for a person's card.
- **Public services' hours, by themselves**, while **Look public services' hours up by themselves** is on (the Contacts settings; on unless you turn it off): when a card, an appointment, a call or an outing names a public service in France (a town hall, the CAF, a tax office), the administration's directory (service-public.gouv.fr) receives the type of that service and the official code of its commune, found on your device from the communes Sioul carries, with Sioul's name and version; for "the CAF" with no town, your own commune's code (your home on the You page). Never your words, a title or a name; OpenStreetMap is never asked by itself. Only on networks your large downloads may use, at most once a day for an office something is planned at within a week; the first lookup is said, with where to turn it off.
- **Looking for a place**, when you press **Search** in **Look for a place**, or **Look for "…" among shops** under a place you type: OpenStreetMap's Nominatim (or the map's search service you chose instead) receives the two fields of that window, what and where (a town, never your street; pressed under a place you type, what you typed and the town of your home, at once), and nothing else, once, with Sioul's name and version and the window's language. A place's card made so is asked again only by OpenStreetMap's own reference of that place. The day's answers are kept on your device, so that the same question is not asked twice in a day; the whole device asks one question a second at most; an AI agent may ask 30 a day.
- **OpenStreetMap's search service** (for the map and the lookup alike) can be replaced by another address, or set to None, in the Contacts settings: its rules ask that an application can be moved off it or stopped without an update, and Sioul is never switched from afar, by design (it fetches no instructions from anywhere), so this setting is that switch. When the service asks Sioul to wait (403, 429), Sioul asks it nothing more that day.
- **An event's place**: when you press **Map** on an event whose place has no point of its own and was never looked up, the same geocoders receive that place, once; while **Suggest addresses as you type** is on (the Agenda's ⚙), the Base Adresse Nationale (France) or Photon (komoot) receives what you type in an event's place, three characters at least, never its title; **Directions** gives the place to the maps app or page it opens.
- **Calendars you subscribe to by their address**, such as a school's timetable: each calendar's address receives a request for its file, with nothing of yours, when Sioul opens and every few hours; France's ready-made holidays come from Etalab's files (on GitHub Pages) and the Ministry of Education's open data (on Opendatasoft), the United Kingdom's from GOV.UK, once a day.
- **A contact's photo** that their card names on the web: the server that holds it receives one request, only when you press **Load the photo** on that card.
- **Pictures beside your mail's senders**: Gravatar receives the SHA-256 hash of a sender's address, which it matches against the addresses its own users registered; the sender's company's site receives a request for its icon (for an address at a provider millions share, such as Gmail, only the provider's own mail); when that site gives none, the site its home leads to, then, for a verified sender, the site the message's links point to most, never a link shortener, a tracker or a social network. Once a week for each site at most, and nothing of your mail goes with the request. Never for spam, forged or hostile mail, nor anything in Junk or Trash; over a metered network, only if you allow it.
- **Your guests, and those you share with**: an invitation to a meeting you organise (its title, times, place, notes and who else is invited), then its changes, goes to its guests from your drafts, which you send, or from your calendar's server when it schedules meetings itself; an agenda or an availability you share goes, through your calendar server or Google, to those you share it with (of an availability, your busy times alone), and your working hours to a Nextcloud while **Send my working hours** is on.
- **Finding someone's encryption key**, when you ask: their domain's Web Key Directory, then keys.openpgp.org, receive the address you write to.
- **Your security key's public key**, when you ask: **Look for it** and **Look for a newer version** ask the address written on the key, the key directory of your addresses' domain (which receives your address), then keys.openpgp.org (your key's fingerprint); **Send it to keys.openpgp.org** gives keys.openpgp.org your public key, and it then mails each address the key names a link to confirm.
- **The AI shield**, only for an address you protect against harassment, and only once you turn on **Let the AI read it first** on its card in Accounts and give your own key for Anthropic's API: every message in that address's inbox that the AI has not read yet, from anyone, those already there when you turn it on included, is sent to Anthropic, the newest first, twenty at a time, to tell its tone and topic. For each, Anthropic receives the subject and the first 4,000 characters of its text, masked as an AI agent gets them: one-time codes, sign-in links, bank account (IBAN), card and French social security numbers are hidden, and a message that gives a password is withheld whole. A message whose answer comes back malformed is sent again later. The answer (a tone, a topic, one neutral line) stays on your device; what Anthropic does with what it receives falls under your own agreement with Anthropic. To stop it, turn **Let the AI read it first** off, or choose **Forget the key** in Accounts. It reads mail only, never Google data, and never the mail of a work or school Microsoft account or of an address signed in on Yahoo's page.
- **GitHub**, if you turn it on: your issues and pull requests are read with your own token. Nothing is written to GitHub.
- **Bitwarden**, when you unlock your vault: your Bitwarden server, with your account, and its own security-key page when your security key is your second step.
- **The sites you pin**, as any browser: each is also asked for its own icon, about once a week.
- **Antivirus signatures**, once a day, on Linux and macOS, only when your system keeps none of its own.

On a phone or a tablet, if you give Sioul Android's notification access, it reads the notifications of the apps you let it see, on that device, to hold them until their time; it keeps none of their words and sends nothing of them anywhere ([Settings](guide/settings.md#this-phone)), with one exception, which you choose: if you turn on **Messages from your phone** in your sharing, the phone sends your other devices the messages its notifications bring, for the apps you choose (its SMS app unless you say otherwise): who wrote, when, and the words, or only who and when. They are encrypted with your passphrase before they leave the phone, pass only through your own sharing folder or server, and are kept a week. A reply you write to one of them on a computer goes to the phone the same way, encrypted, naming the computer that wrote it, and the phone, which takes replies only from a device your sharing counts, hands it to that notification's own Reply; the replies are kept a week, sealed, and what became of each comes back without its words. Never a code, a picture, a blocked sender's message, nor a notification its app keeps secret ([What reaches you](guide/notifications.md#messages-on-your-computers)).

On a phone, if you allow Sioul to read and send texts (Settings ▸ Devices ▸ this phone's card ▸ Texts) and turn on **Texts** in your sharing, the phone sends your other devices all its texts, with the pictures, sounds and videos of its multimedia messages, encrypted with your passphrase before they leave the phone, and kept encrypted on each device that receives them, as an archive that only grows (a text deleted on your phone stays, marked so); a text you write on a computer travels the same way to the phone, which sends it through your carrier. So do the pictures, videos, sounds and contact cards you attach there, as one multimedia message: a picture is written again on the computer before it leaves, from its pixels alone, without its GPS position, its camera, its time or any other detail of its file, and never under its file's name; an animated GIF keeps its frames alone; a video, a sound or a card goes as it is, with whatever its file holds ([Privacy and security](guide/privacy-security.md#pictures-sent-by-text)). They pass only through your own sharing folder or server, never another service. Sioul never becomes your SMS app, never marks a text as read and never deletes one ([Conversations](guide/texts.md)).

On a phone, if you make Sioul Android's caller ID & spam app, Android shows it each call's number before the phone rings; Sioul decides there, on the phone, and sends no number to any server: no lookup. The list of the calls it screened goes to your other devices only, encrypted with your passphrase, while your sharing's part **Calls** is on. A phone's own number, when Android gives it with the permissions Sioul holds for your texts or when you type it on the phone's card, goes the same way, to your own devices only: in what that phone says of itself, and with your settings ([Calls](guide/calls.md#several-phones)). It never answers, records or listens to a call ([Calls](guide/calls.md)).

**Where you are**, only once one of your own places has a Wi-Fi network or a position. A computer on Linux reads the name of the network it is on. A phone reads the name of its network, then its position if the network is not enough, only while Sioul is on its screen and only if you let Android give it the precise location. Each reading is compared on the device with your places, then forgotten. Neither is sent to any service, nor written in a log. What your devices tell each other is which of your places you are at, and since when. It is encrypted, passes only through your own sharing, and is no history. The networks and the positions you gave your places are kept with your details, encrypted in your sharing too ([Your places](guide/contacts.md#your-places)).

**Your own spam filter**, on each of your devices, phones and tablets included. Each device judges the strangers' mail it fetches with the filter's table it holds, and moves or flags it as you chose; each also learns on its own: the first time when you ask (**Train now**), then again by itself once a week, while that device charges and is idle, unless you turn off **Train here, once a week, while this device charges and is idle** on it. A computer trains by itself while Sioul runs on it; a phone or a tablet in its background step, which runs while it shares with your other devices and **Keep this phone in step in the background** is on (**Keep this tablet in step in the background** on a tablet). To learn, Sioul reads from your mail provider, without changing anything there, the messages of every folder but the trash, drafts and sent mail (from Gmail's All Mail, only the archived mail that no other folder holds, never your own messages), and keeps on that device, for each message, its headers, the names and types of its parts and the start of its text, never the attachments themselves, with the language model it learns. To check each sender as it checks the mail it stores, it also reads each message of up to 2 MB whole, in memory only, keeps only the results of the checks, and asks your system's DNS about the senders' domains. What it keeps and the language model stay on that device, and Sioul sends them nowhere: for training, it talks only to your own mail providers, to read, and to your system's DNS; training by itself downloads on any network, unless you choose **Only on Wi-Fi or another unmetered network** on that device. To train by itself, it asks the device itself whether it is on mains power, saving power, idle or locked (a phone or a tablet: its screen off), whether its network is metered, and its battery's temperature, and keeps none of it. The result, a table of numbers with no word of your mail in plain text (each word under a hash), stays on the device that made it, as does the table of your mail's topics learned beside it; if you share between your devices with the part **Spam filter** on, the newest of these tables goes, encrypted with your passphrase, only to a device of yours that does not learn itself (an older Sioul, a new device not trained yet, one whose training is turned off or was stopped for running past 30 minutes). What you said is spam or not on each device (which message, where and when; never a word of it) goes to your other devices the same way, so that none flags again what you corrected on another. If you import outside training material on a computer (`sioul spam import`: mail labelled elsewhere, its subjects and texts), it stays there, apart from your mail, never shared, until you remove it. Nothing of it goes to the developer or to any other service. If you connect an AI agent yourself, it can run the filter's own tools, which report its numbers and list its worst mistakes by sender and subject, with codes and account numbers masked; the company behind the agent then receives what it reads, unless you keep those tools from it ([Using an AI agent](guide/ai-agent.md#the-spam-filters-tools)). It learns from your mail only: never from data received from Google ([Privacy and security](guide/privacy-security.md#your-own-spam-filter)). Under **Train now**, a sentence names the addresses it learns from: pressing it is your consent, for each, as Microsoft's terms ask for a Microsoft address. Each device keeps the list of the addresses named at your last press there, and learns from a Microsoft address, by itself or for an AI agent, only when it is on that list; from a work or school Microsoft address, never.

The complete list, with when each happens: [Privacy and security](guide/privacy-security.md#what-leaves-your-computer-and-when).

Sioul has no analytics, no advertising and no tracking, and sends no crash reports: when it stops on an error, it leaves a report on your device, cleared of messages, addresses and names, which goes nowhere unless you copy it yourself.

## Security

Connections to Google, Microsoft and Yahoo use HTTPS. Each sign-in follows the provider's guidance for installed applications: its page opens in your browser, and Sioul receives the answer on your own device only (a loopback address), checked with PKCE and a state value. With Microsoft, Sioul holds no secret at all, and its tokens go to Microsoft's sign-in service and to Microsoft's own mail servers, named exactly, never elsewhere; a Yahoo or AOL sign-in's tokens go likewise only to Yahoo's or AOL's sign-in service and their own mail servers. A Nextcloud's sign-in follows its own login flow: its page opens in your browser, and Sioul asks that server alone for the result; an answer that names another server is refused, and nothing of it is kept. Passwords and tokens are kept in your system's keyring. What you share between your devices is encrypted on your device before it leaves it.

## This website

This website has no analytics, no advertising and no cookies, and loads nothing from other sites. It is hosted by GitHub Pages, which keeps its own server logs under [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

## Changes to this policy

Any change is published on this page, with a new date. The history of this page is public, in Sioul's repository.

## Contact

Questions about this policy, or about your data: [GitHub issues](https://github.com/aurelienpierre/sioul/issues).

The developer holds none of your data, so there is nothing of yours to ask the developer for, correct or delete: everything Sioul keeps is on your device and in your own accounts, where you can read it, change it or delete it.
