---
description: Getting started with Sioul - the four ideas it rests on, then its base set up in six steps (install, one mail address, your hours, your agenda and tasks, a first task, who may reach you) and a first calm day lived with it, morning to evening.
---

# Getting started {#getting-started}

This page takes you to a first calm day with Sioul's base: your mail, your agenda, your tasks and your notes, around the Porch, your inbox for everything that needs your attention, where new things wait. It keeps to the common case, and each step ends with the page that says the rest.

Nothing has to be done at once. Each step is useful on its own, Sioul works with whatever you give it, and what you move, delete or send yourself can be undone for ten seconds. The other places of the left column (projects, budgets, papers, health…) wait until you need them.

## Four ideas to know first {#four-ideas}

1. **You decide what gets through, and when**: you say once which hours are for work and which for your own admin, and nobody's work reaches your evening.
2. **Being shown is not being interrupted**: new things wait on the **Porch**, checked and sorted, until you look; only what you allowed may interrupt you, such as a code you just asked a site for.
3. **One next step, and nothing is overdue**: Sioul lays your tasks around your events, meals and rest, shows the one step to take now with its reason, and starts again from today when a date has passed.
4. **Sioul keeps the links**: a message, the task it asks for, the appointment and the person who wrote open one another, so you do not have to remember where things are.

Sioul names its places in words of its own; this page gives each with a plain one the first time, and [Sioul's words](glossary.md) lists them all.

Your mail, calendars, tasks and contacts stay in your own accounts, on your providers' servers; Sioul keeps copies of them on your devices to work with. Everything else stays on your devices, and travels between them only through a sync service of your own, sealed before it leaves (your notes and papers may stay plain files there, as you choose). Nothing reaches the developer. [What Sioul is for, and for whom](../index.md)

<figure markdown="span">
  [![The Porch in working hours. At the top, the button Show all mail here, now, and at the right "Open until 17:00.", its ? and its settings; then its sections, each a heading in the accent, its arrow before its words and its "?" after them, its rows on one surface: Right now, a confirmation link and a code from verified senders, each with its shield, the code with Copy; a project's mail, Fernhill Library — website, two messages; From yourself, one; From people you know, two; then the heading Sites; each message with who sent it, its subject and its time, then a tick (Mark read), ✕ (Dismiss) and, for mail, its ⋮.](../assets/screens/porch.png){ loading=lazy }](../assets/screens/porch.png "Open the picture at full size")
  <figcaption>Codes on top, then each section, a row per new thing.</figcaption>
</figure>

## Set it up {#set-it-up}

Six steps. After the third you have a calm mailbox: you can stop there and come back another day.

### 1. Install Sioul {#install-sioul}

Download the package for your system from [the releases page](https://github.com/aurelienpierre/sioul/releases/latest), and confirm the first opening as your system asks: [Install](install.md) says what to press on Windows, macOS, Linux and Android.

Sioul opens on the **Porch**. On a new device its first cards ask once, each until you answer it or leave it as it is: **Join your other devices** (on your first device, **Leave as is**: [a second device](second-device.md) comes later), **Your hours are not set** and **Your night is not set**.

Sioul is made to stay open. On a computer, closing its window hides it in the system tray, where it goes on fetching mail and keeping your reminders; **Quit Sioul** is in the tray icon's menu, or ++ctrl+q++ ([Keep Sioul open](first-steps.md#keep-sioul-open)).

### 2. Add one mail address {#add-your-mail}

1. Open **Accounts** (the person icon, at the bottom of the left column), then the **Add an account** tab.
2. Type your **email address** and choose **Find the server**. Sioul says what it found, and where from.
3. Type your **password**, which goes to your system's keyring and nowhere else, then **Connect and add**. Gmail, Yahoo Mail and Microsoft's addresses take an app password or their own sign-in page instead: [The window and signing in](first-steps.md#gmail-and-google-workspace) has each.
4. On the address's card in **Your accounts**, unfold **Settings for this address** and tick **What this address is for**: work, your admin, leisure, or several. Until you say, an address counts as work, so that it never reaches your evenings.

**What you see**: within a minute the Porch fills, each message in its lane (people you know, newsletters, what is set aside), and the codes and sign-in links you ask a site for come in **Right now**. **Mail** keeps everything, newest first, with no counts. Fetching changes nothing on your mail server: Sioul writes there only when you act. [The Porch](porch.md), [Mail](mail.md)

### 3. Set your hours {#set-your-hours}

The Porch's **Set my hours** opens **Settings ▸ Hours**: your **Working hours** and your **Hours for your admin**, each day on or off, with one range of hours or several; every other time is leisure. Your usual meals and your night are set in the same tab (the Porch's **Set my night**).

**What you see**: the Porch says "Open until 17:00." in your hours, and outside them only when it opens next; a work address's mail waits for work hours, your admin's for its own. This is the step that makes Sioul calm. [Hours](hours.md)

### 4. Bring your agenda and your tasks {#add-your-calendars-tasks-and-contacts}

They come from the server that already holds them:

- **The same provider as your mail** (Nextcloud, Fastmail, iCloud, your host): **What this server offers**, on the mail address's card, adds its calendars, task lists and address books in one click.
- **Another CalDAV and CardDAV server**: **Accounts ▸ Add an account**, under "Add contacts and calendars".
- **Google**: under "Google calendars, contacts and tasks", **Sign in with Google**, on Google's own page.
- **No server**: Sioul keeps lists on this device only. With no list yet, the Tasks page shows the form of a new list in its place: choose this device there.

Microsoft's calendars and contacts are out of reach: Microsoft does not offer them through the open standards Sioul speaks.

**What you see**: **Agenda** opens on **What comes**: today in full, then only the days that hold something. Your events stay standard events on their server, which your phone and your other programs see. [The window and signing in](first-steps.md#add-your-calendars-tasks-and-contacts), [Agenda](agenda.md)

### 5. Make one task {#make-one-task}

On **Tasks**, **New task**. Its list and what it is for come first, ticked in advance from your hours and the list; then its title, "Call the tax office", and, if you like, how long it takes. The task is made as soon as it has a title.

**What you see**: **Now**, your next task and why, shows one step, why it comes now and about how long it takes, with **Start**, **Done** and **Not now**. **Not now** is honoured without argument: the step comes back tomorrow. [Tasks](tasks.md)

### 6. Read who may reach you, once {#who-may-reach-you}

Nothing to set. **Settings ▸ What reaches you**, your notification and interruption rules, says the usual rule in a sentence per circle of people (your contacts when you are awake, their mail in your work and admin hours; everyone else in your work and admin hours), then your exceptions: none yet. The people in your address books are your contacts; a stranger's first message waits in the Porch's screener, and **Let this address in** lets their next ones through. [What reaches you, and when](notifications.md)

## A first calm day {#a-first-calm-day}

Nothing more to set. This is a day once the six steps are done.

- **Morning.** The Porch opens with your first hours, and says until when. A code you ask your bank's site for comes at once in **Right now**, with **Copy**, whatever the hour. **Done for now** closes the Porch on what it showed: nothing is deleted, nothing is marked read.
- **The first step.** **Now** gives one step and why it comes now. **Start** opens a focus session on it; **Done** ticks it and gives the next.
- **Before an appointment.** One quiet reminder, a quarter of an hour before it and the time you keep to get there: "14:00 · Town hall, in 45 minutes". No sound, never repeated ([Reminders](agenda.md#reminders)).
- **Lunch.** Your usual meal stays yours: the plan lays your tasks around it, and around your events.
- **The end of work.** The status line offers **Work done for today**, and one quiet notification says "Work hours are over", once. A short screen says when work comes back and its first step, and nothing of what was not done ([The end of the day](tasks.md#the-end-of-the-day)). Until then work rests: its mail waits, and Now shows only what fits the hour ([Quiet time](hours.md#quiet-time)).
- **Evening.** Your admin's mail comes in its hours, if some are in the evening; the rest is leisure. **Day done, before sleep**, at the bottom of the places, closes the whole day.
- **The next morning.** A task whose date passed is not late: the plan starts again from today.

<figure markdown="span">
  [![The Tasks page on "Now". At the top, the tabs Now, The day, Routines, List, Board and Gantt, the Tasks settings at their right; then "How is today?" with Clear (chosen), Haze and Fog. In the middle, when the steps that need an open office come back, and how much time the steps take until the next date, out of how much room, then one card, "The next step": "Sketch two layouts for the homepage", "Part of: Fernhill: homepage mock-up · Fernhill Library — website", why it comes now ("Second step of “Fernhill: homepage mock-up”.", "You started it.", that Send the mock-up to Iris waits for it and belongs to a task with a date, "It frees two other steps."), "About 4 h" and where you stopped, with Start, Done, Put off…, Details and What makes it hard?. Below, "After that": "Send the mock-up to Iris", "About 30 minutes · Waits for: Sketch two layouts for the homepage"; then "Other choices" and "Done this week", folded; at the bottom, Work done for today and the link The whole day.](../assets/screens/tasks-now.png){ loading=lazy }](../assets/screens/tasks-now.png "Open the picture at full size")
  <figcaption>Now: one step, why it comes now, and the one after it.</figcaption>
</figure>

## When you need it {#when-you-need-it}

- **Your notes**: **Notes** asks once for a folder, with **Choose a folder…**. Your notes stay Markdown files there, an Obsidian vault or Nextcloud Notes' folder as it is, and their boxes tick as you read ([Notes](notes.md)).
- **The sites you check**, your bank's secure mailbox, the tax office, a chat: **Sites ▸ Pin a site**, logged in once, their notifications held for your hours ([Sites](sites.md)).
- **A second device**, a phone beside a computer: [A second device](second-device.md).
- **A moment off**: in the card **Now**, behind the status line's door, **Free time** takes time off now (now is leisure, and work waits); at the end of the status line, **Too much** stops everything for a while, for a moment that is too much ([Free time and Too much](pauses.md)).
- **What goes with what**: **Ties**, at the foot of any card, shows the links between related things, a message, its task, the appointment and the payment ([Ties](ties.md)).
- **The window, its keys, and each provider's sign-in**: [The window and signing in](first-steps.md).
- **Mail that can wait, labels, tasks that wait for each other**: [Going further](going-further.md).

## Sioul for… {#sioul-for}

What Sioul adds for what you do, one page each, each stringing the places above into a setup and a day:

- [People with ADHD](for-adhd.md): empty your head to an AI agent, which writes it into tasks and appointments; then one next step, and time you can see.
- [Autistic people](for-autistic-people.md): fewer decisions and less on screen, rules an agent writes and you turn on, days that keep their shape.
- [When energy is limited](for-limited-energy.md): with ME/CFS, long COVID, long-lasting pain, depression or after burnout, a plan that starts light, learns what a day holds and keeps time free.
- [Parents](for-parents.md): your children's agendas, the school's timetable, one adult for each event, and two homes.
- [Consultants and freelancers](clients.md): a project per client, time counted as you work, the invoice made from it.
- [Developers](for-developers.md): GitHub's issues as tasks, its mail tied to them, your notes beside them.
- [Co-working](for-coworking.md): your busy times shared with the space, never what fills them.
- [Beauticians](for-beauticians.md): a Planity salon's appointments, your stock, gift cards sold by mail.
- [Craftsmen and artists](for-makers.md): materials and packaging counted, each sale's shipping as a task, market days.
- [Health professionals](for-health-professionals.md): your own admin, patients kept from AI agents, and one certified host for what leaves your devices.
