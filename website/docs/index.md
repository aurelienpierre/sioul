---
title: Admin that adapts to you
description: "Sioul is a personal administrative environment, trauma-informed and designed from research for the people admin costs most: neurodivergent people, people affected by PTSD or trauma, by ME/CFS, long COVID, an eating disorder or admin anxiety, and anyone whose energy or thinking is limited. It fits the demands of work, institutions and money around what a person can give (attention, energy, health and rest first), lets them decide what may reach them and when, and keeps the links between mail, tasks, appointments, papers and payments. Free software, on your own devices, designed as an act of care, from research."
---

# Sioul

*Sioul* [siwl] is Breton for calm, peaceful, silent.

**Most software expects people to adapt to it. Sioul adapts the demands of the world to the person.**

Modern admin assumes someone always available and always at full strength. Sioul starts instead from what you can give today, your attention, your energy, your health and your rest, and fits work, institutions and money around it.

<div class="sioul-download" markdown>
**Download Sioul**, the latest version:
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-windows-setup.exe">Windows</a>
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-macos-universal.dmg">macOS</a>
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-x86_64.AppImage">Linux (AppImage)</a>
<a class="md-button" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul.flatpak">Linux (Flatpak)</a>
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-android-arm64.apk">Android</a>

[How to install](guide/install.md) · [what each system lacks](guide/compatibility.md#systems) · [every version and its notes](https://github.com/aurelienpierre/sioul/releases) · [source code on GitHub](https://github.com/aurelienpierre/sioul). It is young and changes often.
</div>

A letter from the tax office, the task it asks for, the appointment, the document, the person who sent it and the payment all belong to one matter. You do not have to keep their relationships in your head: Sioul keeps them.

**Sioul is a personal administrative environment.** It gathers what modern life scatters across mailboxes, websites, calendars, task lists, folders and banks, and brings forward only what belongs in your attention now. It runs on your own devices.

**It is not an ecosystem: it is a binding interface between open standards.** Your mail stays on its IMAP server, your agendas and tasks on CalDAV, your contacts on CardDAV, your files on WebDAV or any drive, your notes in Markdown, your sealed mail in OpenPGP, your passwords in Bitwarden, your security keys on WebAuthn and FIDO2. Sioul binds them through the links it keeps between the things they hold (a message, its task, its appointment, the person who wrote; from any of them, **See them all** opens its network graph, [Ties](guide/ties.md)), and the people around you are never trapped in it: they keep their own standard tools. A parent brings the school timetable from Skolengo into a CalDAV calendar shared with the other parent, who reads it and adds to it with DAVx⁵, Thunderbird or Nextcloud, without Sioul. Planity's bookings become a calendar and an address book, GitHub's issues a task list, the same way. Sioul's mail filters sort your mail on the IMAP server itself, so that any other mail program finds it sorted. [Your admin stays usable without Sioul](guide/without-sioul.md)

**It is not a productivity app.** It does not try to make you do more, answer faster or keep up with everything: it tries to make admin ask less of you. It is designed as [an act of care](guide/why.md#an-act-of-care).

**For anyone whose capacity is limited or changes from day to day.** Sioul is designed, from published research, for the people admin costs most: neurodivergent people, people affected by trauma, anxiety, depression or burnout, by an illness that limits energy or thinking, and anyone who knows admin anxiety. It needs no diagnosis and guesses nothing: you say what you can do. [Who it is for, and why](guide/why.md#who-it-is-for)

## The other way round

<div class="sioul-wide-table" markdown>

| Most software | Sioul |
|---|---|
| Your obligations fill the day; your needs fit around them. | Your needs shape the day; the work fits around them. |
| Every app decides when it may interrupt you. | You decide what may reach you, and when; the rest waits for its time. |
| Each kind of thing has its own program, and you keep the links. | Each piece is tied to the others, and Sioul keeps the links. |
| A missed date becomes overdue work. | The plan starts again from today. Nothing becomes a debt. |

</div>

**These are not four interface choices. They are the four rules from which the rest of Sioul follows.** Mail, calls, the agenda, tasks, health, budgets and the phone are not separate modules side by side: they are the same four rules, each time applied to one kind of thing. They belong together because each one makes demands on the same limited attention: yours.

## One matter, from beginning to end {#one-matter}

One letter, followed through what Sioul does with it today. Each step leads to the page that says the rest. <small>This walkthrough describes the version being developed; what the download holds: [What is built](guide/status.md).</small>

1. **A letter arrives.** You scan a letter from the hospital, or a scanner drops it in your letters' folder. Sioul reads it on your computer and, a minute or two later, it waits on the Porch, your inbox for everything that needs your attention, in the hours you chose for it, as a card: who sent it, what it asks, "An appointment: Thursday 12 November at 14:15." Nothing rings. [Paper letters](guide/papers.md#paper-letters)
2. **The appointment, with its ties.** **Into the agenda** adds the appointment to your agenda; **Add steps and a list**, on its card, makes the task that prepares it: its steps (find the papers, write the questions) and what to bring. The bus there and back belong to the appointment: Sioul keeps that time free and tells you when to leave. The appointment opens its letter, its steps and its rides, and each of them opens it. [A task before an event](guide/tasks.md#a-task-before-an-event) · [Ties](guide/ties.md)
3. **The work, planned around you.** Your meals, your rest and your night are kept free first, then the time around the appointment. The steps go into your admin hours, on the days with room, before you leave, one at a time on **Now**, your next task, with the reason it comes now. A day you call foggy holds less; a step not done by its day moves on, never overdue. [Tasks](guide/tasks.md) · [Meals and rest](guide/health.md#meals-rest-and-sleep)
4. **The bill, matched with its payment.** The bill that follows comes as another letter: its card reads the amount and the day, and **A payment…** puts it in your budgets, expected. When you take in your bank's export, Sioul recognises the bank's line as that payment, first by a reference they share, then by the amount, the day and the payee, and the letter stays beside the bank's line. [A letter's card](guide/papers.md#the-card) · [Budgets](guide/budgets.md)

<figure markdown="span">
  [![The day: the tabs Now, The day (chosen), Routines, List, Board and Gantt, the Tasks settings at their right; then ‹ and › around "Today, Monday 28 December", the clock and ⋮; then one list by time, each row's hour at the left and its length or end at the right: 09:00 Weekly planning, until 10:00, an appointment marked by a bar; 09:05 "Thank Oskar for the photos", 15 min, its circle filled and its words struck through; 10:15 Fernhill: homepage review, until 11:15, another appointment; 11:20 Sketch two layouts for the homepage, 160 min; 17:00 Send the meter reading to Brightwatt, 15 min; then, marked "–", Passport: book an appointment at the town hall, 15 min; at the bottom, the empty field "A line".](assets/screens/tasks-day.png){ loading=lazy }](assets/screens/tasks-day.png "Open the picture at full size")
  <figcaption>The day: the appointments and the steps, one list by time.</figcaption>
</figure>

## Rules: automation across your standards {#rules}

The links above are Sioul's to keep, and they are what binds your standards together. Rules are the automation on top of them: a rule says in one sentence what Sioul does by itself when something happens. A missed call from someone you know becomes a task, "Call back …", done by itself once you have spoken with them. A bill that arrives creates a task to pay it. The tax office's mail joins its project as it arrives. Some ties need no rule at all: a contact's card lists, as links, every message that person sent you, when something proves it is theirs. Rules run on your own devices, your phone sorting while your computer sleeps, with no server of ours and nothing to sign up for; what travels between your devices is sealed first. Rules start from messages, calls, texts and paper letters, tasks, appointments, notes, contacts and papers, bookmarks and projects, money movements, invoices, contracts and supplies, your sites and the moments of your day: they act across the standards that hold those things, and each record stays in its own place. We have not surveyed other software; among the tools we know, none acts across the things of your admin this way. Rules have a place of their own, beside Accounts and Settings at the foot of the places. What a rule can start from, test and do, and how what it did comes back: [Rules at a glance](guide/rules.md#at-a-glance).

## Sioul's words {#sioul-s-words}

Sioul names its places in words of its own, chosen to say what each is for. The ones you meet first, each with a plain one:

- the **Porch**: your inbox for everything that needs your attention;
- **Now**: your next task, and why;
- **What reaches you**: your notification and interruption rules;
- **Free time**: time off, taken now; **Pause**: everything stopped for a while, for a moment that is too much;
- **Ties**: the links between related things.

All of them, with what each does: [Sioul's words](guide/glossary.md).

## Where it stands

Sioul is young and changes often; it is used every day. This guide describes the version being developed, ahead of the latest release: [what is built, what the latest release holds, and how far each part was tried](guide/status.md). Packages for Windows, macOS (Apple silicon and Intel), Linux (AppImage and Flatpak) and Android (64-bit phones and tablets, Android 9 and later) are on [the releases page](https://github.com/aurelienpierre/sioul/releases/latest) ([Install](guide/install.md)): built and tested by GitHub, used daily on Linux and on an Android phone, little tried elsewhere yet.

It is made by one person, in the open: no support is promised. Questions and reports are welcome in [GitHub issues](https://github.com/aurelienpierre/sioul/issues).

## Where to start

Start from what you want to do: [What do you want to do?](guide/find-your-way.md) takes each need, from your mail and calendar together to the admin of several people, to the pages that say how.

New to Sioul? [Getting started](guide/getting-started.md) sets up the base in six steps and walks a first calm day with it, and [Going further](guide/going-further.md) follows it. Step by step:

1. [Install Sioul](guide/install.md).
2. [Get started](guide/getting-started.md): one mail address, your agenda and your tasks; [The window and signing in](guide/first-steps.md) has each provider's sign-in.
3. [Set your hours](guide/hours.md), so that work, admin and rest each have their time.
4. [See what reaches you, and when](guide/notifications.md), said in sentences, and change what does not suit you.
5. Then read about [the Porch](guide/porch.md), where new mail waits.

Or find the page for what you do:

- [People with ADHD](guide/for-adhd.md): a weekly time to plan, a few minutes each day to correct the course, and one next step in between; an AI agent can empty your head into tasks and appointments.
- [Autistic people](guide/for-autistic-people.md): fewer decisions and less on screen, rules an agent writes and you turn on, a week looked at once and days that keep their shape.
- [When energy is limited](guide/for-limited-energy.md): with ME/CFS, long COVID, long-lasting pain, depression or after burnout, a plan that starts light, learns what a day holds and keeps time free.
- [Parents](guide/for-parents.md): your children's agendas, the school's timetable, one adult for each event, and two homes.
- [Consultants and freelancers](guide/clients.md): a project per client, time counted as you work, the invoice made from it.
- [Developers](guide/for-developers.md): GitHub's issues as tasks, its mail tied to them, your notes beside them.
- [Co-working](guide/for-coworking.md): your busy times shared with the space, never what fills them.
- [Beauticians](guide/for-beauticians.md): a Planity salon's appointments, your stock, gift cards sold by mail.
- [Craftsmen and artists](guide/for-makers.md): materials and packaging counted, each sale's shipping as a task, market days.
- [Health professionals](guide/for-health-professionals.md): your own admin, patients kept from AI agents, and one certified host for what leaves your devices.

## Read further {#read-further}

- **[Why Sioul works this way](guide/why.md)**: what gets through and when, your devices following the same rules, a filter that learns what can wait, your letters back in your mail, sealed; the day around your needs; the links Sioul keeps; your people; working for yourself; an act of care.
- **[Built on research, and on refusals](guide/research.md)**: six findings and the rules they give, and what Sioul refuses.
- **[How Sioul is built](guide/how-it-is-built.md)**: no server to run, the phone doing the work that never stops, one configuration for every device, and mail sorted on the server for every mail program.
- **[Your admin stays usable without Sioul](guide/without-sioul.md)**: standard protocols and files; what Sioul adds stays readable as plain text.
- **[Privacy and security](guide/privacy-security.md)** and **[A security plan you can live with](guide/security-plan.md)**.
- **[For technical readers](guide/technical.md)**: security by default, how mail is checked, the spam filter, OpenPGP and security keys, the sharing's encryption, the standards.
- **For developers**: [the design notes, the architecture, and how to build and test](dev/index.md).

Your Google calendars, contacts and tasks can come too. If you sign in with your Google account, Sioul reads and writes them, only to show them beside the rest of your admin and to save the changes you make there, and keeps a copy on your device. Nothing goes to the developer. What it reads, where it keeps it, and how to take the access back: [privacy policy](privacy.md#google-calendars-contacts-and-tasks).
