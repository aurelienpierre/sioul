---
description: How Sioul is built - no server and no central database, the phone doing the work that never stops, one configuration for every device, a drive you already have as the meeting point, mail sorted on the server for every client, and where it comes from, Virtual Secretary.
---

# How Sioul is built {#how-sioul-is-built}

A tool meant to take admin off a person cannot hand them a server to run. So Sioul has none: your devices do the work between them, through the accounts and the drive you already have. This page says how, what it makes possible, and where it stops today. The details of each part are on their own pages: [Sharing between your devices](sharing.md), [Privacy and security](privacy-security.md), [Your admin stays usable without Sioul](without-sioul.md).

## No server, by design {#no-server}

- **No central database.** Nothing holds anyone's data in one place: each of your devices keeps its own complete copy, in ordinary files and standard formats, Sioul's own sealed on a computer's disk. Your mail, calendars, tasks and contacts stay on the servers of your own accounts (IMAP, CalDAV, CardDAV), where any other program reads them too. Nothing reaches the developer.
- **No server of Sioul's to run.** There is nothing to install on a machine of your own, to rent, to update or to keep safe.
- **No background jobs to set up.** No scripts to write, no scheduled tasks, no Cron. What must keep running runs on a device you already carry (below).

## The phone does the work that never stops {#the-phone-does-the-work-that-never-stops}

A computer sleeps, closes and travels in a bag. An Android phone stays on all day, on the network, close to you, and Sioul ties it closely to your computers. So what must go on while every computer is closed runs on the phone, in the background, with one quiet notification ("Sioul keeps your devices in step"):

- **your devices kept in step**: do-not-disturb pressed at a computer reaches the phone within minutes, and a dose marked on one device is known on the others ([Sharing, on Android](sharing.md#on-a-phone));
- **calls screened** by the rules you set, from any device ([Calls](calls.md));
- **your mail fetched and sorted**: each new message checked, your own spam filter moving what it should into the Junk folder, your mail filters acting on the server ([below](#mail-sorted-for-every-client)).

The phone wakes every two to fifteen minutes, and sleeps in between. Measured on a phone in October 2026, on mobile data, it cost about 4 % of the battery over almost fifteen hours.

**What it needs**: sharing set up on the phone (the background work starts with it); **Keep this phone in step in the background**, on unless you turn it off, in **Settings ▸ Devices**, this phone's card; **Allow in the background** there too, or Android may stop Sioul to save the battery; and each mail account's password typed once on the phone, since passwords never travel.

**When the phone fetches mail**: every quarter of an hour all day, and every hour during the night you declared in your [hours](hours.md) (a nap too), whatever reaches you, so that your mail is sorted on the server around the clock. It says nothing unless something reaches you: what it fetches is told only as your hours and [what reaches you](notifications.md) say. At night, as usual, nothing is told; in the morning, "The Porch opens" names what came. When someone on **Always through** may reach you at night, the phone looks every quarter of an hour then too. These rounds come with the phone's usual wake-ups, so its radio wakes no more often; each costs one connection per address.

## Configure once, every device follows {#configure-once}

- **One configuration for all your devices.** Your accounts, mail filters, rules, hours, who may reach you and the rest of your settings are set on one device and reach the others, sealed, setting by setting, the later change winning. Accounts travel without their passwords: each device asks for its own once, typed or [from Bitwarden](accounts.md#an-account-from-your-other-device).
- **What belongs to one device is said of it, from any device.** Its name; what it is for (**Work**, **Your admin**, **Leisure**: a phone kept for work, another for personal matters) and what comes forward on it at each time; a phone's number and who may ring on it. You say it once, from the device in your hand, and it travels with the rest ([What each device is for](hours.md#what-each-device-is-for), [Several phones](calls.md#several-phones)).
- **What stays on one device alone**: where its folders are, its time zone, how text reads on its screen, what it is, whether it keeps in step in the background, whether its spam filter trains there, and which parts it shares ([What travels with you](settings.md#what-travels-with-you)).

## A drive you already have, as the meeting point {#a-shared-drive}

- **Any drive with a sync app.** Your devices meet in a folder that a sync app you already use carries: Nextcloud, Dropbox, Syncthing, Google Drive, OneDrive, or another. With a Nextcloud server (Murena's and ownCloud's included), Sioul can also read and write that folder itself over WebDAV, so that a phone needs no other app ([Works with](compatibility.md#sharing-between-your-devices)).
- **No races between devices.** Each device writes only its own file in the folder, and never touches the others': two devices never write the same file, so the sync app never has to choose between them. Each change is merged entry by entry, the later one winning, by a clock that never runs backwards; a note changed on two devices is put together when the changes are in different places, and keeps both versions otherwise. The sync app only has to carry new files and files that grow, late or out of order ([How it works](sharing.md#how-it-works)).
- **Only sealed data there.** Every change is encrypted on your device before it is written into the folder, with a key made from a passphrase you choose: the drive and whoever runs it see which device wrote, when and how much, never what ([What it protects](sharing.md#what-it-protects-and-what-it-cannot-hide)). One exception is yours to choose: your notes, papers and letters may go to your Nextcloud as plain files, so that Nextcloud Notes and Obsidian read them there ([Plain files on your server](sharing.md#plain-files-on-your-server)).

## What it makes possible: mail sorted for every client {#mail-sorted-for-every-client}

Your mail filters and your own spam filter act on the IMAP server itself: a message is moved, archived, marked read, flagged, given a keyword or put in the Junk folder there, not only in Sioul's window. So every mail program finds the inbox already sorted: Sioul on your other devices, and equally a webmail, Thunderbird or your phone's own mail app.

- **Set once, run by one device, the phone first.** Your filters travel with your settings. The computer you are using sorts your mail at once, as it arrives. The rest of the time, while a phone keeps in step in the background, the phone sorts it, and your computers leave the sorting to it; with no phone running, the computer you used last does it. Each message is marked on the server before it is moved, so it is sorted once, even while one device hands the sorting to another. If the phone stops (switched off, out of battery), a computer takes the sorting over within an hour and a half, and sorts what came meanwhile ([Filters](mail.md#filters)).
- **Kept going by the phone.** With the phone in the background, this goes on while every computer is closed, at the rhythm above.

Sorting that every client sees usually takes a server of your own, running scripts on a schedule. Here it takes the phone you carry anyway, and the accounts you already have.

## Where it comes from: Virtual Secretary {#virtual-secretary}

Sioul's author wrote [Virtual Secretary](https://github.com/aurelienpierreeng/VirtualSecretary), begun in October 2022: "a Python framework to connect to email/contacts/agendas servers and write automated rules for efficient workflows". It was the prototype of Sioul's workflow: filters that cross-check mail, contacts and calendars, and sort the mail on the IMAP server. Each filter was a Python script, and running them in the background took a server and a Cron job every ten minutes. That works for someone who runs a server; it is out of reach for most of the people Sioul is for.

Sioul carries that workflow on without Python scripts, Cron or a server: filters are sentences in a calm editor, and the phone does the watching.

Sioul's language tools come from there too. Its tokenizer, which both the spam filter and the mail topics read with, is Virtual Secretary's, rewritten in Rust: the same normalisation, the same placeholders for links, dates, prices and the like, the same stemmer for French and English. Virtual Secretary's way of classifying mail (word vectors learned with fastText, averaged over a message and handed to a support-vector machine, whose scores Platt's method turns into probabilities) lives on as one of the spam filter's two models. Its default is now fastText's own classifier, which measured better on real mail; both are folded into a compact table that every device, phones included, reads ([Your own spam filter](mail.md#your-own-spam-filter); for developers, [what the spam filter took from Virtual Secretary](../dev/virtual-secretary.md#what-the-spam-filter-took-from-virtual-secretary)).

## Not there yet {#not-there-yet}

- **A phone that does not share**: the background work runs only once sharing is set up on the phone.
- **Phones other than Android's**: none.
