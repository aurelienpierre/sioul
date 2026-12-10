---
description: Rules in Sioul - automation across the things Sioul keeps, each in its own open standard - on an event, a rule does what you said once - a missed call becomes a task that closes once you have spoken, a message joins its project or makes a task; on your own devices, no server, sealed between them; one table on the Rules page, in the bar with Accounts and Settings; each act said once, with Undo where it can be taken back; what a rule may never do.
---

# Rules

!!! note "In 0.4.0"
    This page describes Sioul as it is being developed (the code on `main`). The rules it describes are in 0.4.0, the version you can download since 10 December 2026; in 0.1.0, each place kept its own settings (a project's routes, Mail's filters, a topic's senders). What is built, and how far each part was tried: [What is built](status.md).

## Why rules matter {#why-rules-matter}

Sioul keeps the things of your admin, messages, tasks, appointments, calls, contacts, projects, papers, each in its own open standard, and the links between them: the call that needs an answer, the task that answers it, the project a letter belongs to, the person who wrote. Those links are what binds your mail, your agendas, your contacts and your files to one another ([Not an ecosystem](why.md#not-an-ecosystem)); from any thing, **See them all** on its card opens its network graph, "Ties of …": what it is tied to and what those are tied to, up to four steps, both ways, drawn on a computer and as an outline on a phone ([Ties](ties.md)). Rules are the automation on top of them: you say once what Sioul does by itself when something happens, and from then on it acts, across the boundaries between those standards (a call on your phone makes a task in your CalDAV list, a message read over IMAP goes to its project), on each of your devices, saying each thing it did, with **Undo** wherever it can be taken back ([Protected by default](#what-is-protected)).

What rules do today:

- **A missed call becomes a task.** Someone in your address books calls and nobody answers: Sioul makes "Call back …", in your usual list. A call of yours that did not reach them makes "Call … again". Once you have spoken with them, the task is done by itself ([Calls](#calls)).
- **A message makes a task.** "When a message from your phone company brings a bill: make a task from my model *Pay the bill*, due three business days later." The task keeps its tie to the message, so that opening one shows the other.
- **Messages join their project by themselves.** "When a message arrives from the tax office with “notice” in its subject: tie it to the project Taxes 2025." The project's page then holds it, with everything else of that case.
- **Sioul's own presets** do more of this, each on until you turn it off: a refused payment becomes a task to pay again, sending a message written from a task marks that task done, a sign-in notice is filed with its code ([Presets](#presets)).

Some links need no rule at all: a contact's card lists every message that person sent you, each a link, when something proves the message is theirs ([Ties](ties.md)).

**On your devices, with no server.** Rules run where your data is, on your phone and your computers: the phone runs them as it fetches your mail in the background, so that your computer finds the work done. A task a rule makes in the phone's background is written in the phone's copy of its list; it reaches the list's server at the next synchronisation of that account by Sioul's window on the phone, which the background step does not start, so another device or app may see it later. There is no server of Sioul's that reads your mail to sort it, and no account to make. Sioul's own files, your rules and what they did among them, are sealed on each device, and travel between your devices sealed too, through a folder your own sync app carries ([Sharing](sharing.md)); your notes, papers and letters stay plain files of yours, on purpose ([Your admin stays usable without Sioul](without-sioul.md)). We have not surveyed other software; among the tools we know, none acts across the things of your admin this way, on your own devices, without a server of its own.

**Links bind; rules act.** Sioul is not an ecosystem but a binding interface between open standards ([Not an ecosystem](why.md#not-an-ecosystem)): what binds is the links Sioul keeps between things. A rule is automation: on an event, it does an action across the boundaries between standards, and each thing it touches stays in its own, the message on its IMAP server, the task in its CalDAV list, readable by any other program and by the people you share them with.

**What a rule starts from, and what comes next.** A rule starts from a message, a call, a text, a task, an appointment, a note, a contact, a paper, a paper letter, a contract, a site, a money movement, an invoice, a supply, the clock, a bookmark or a project, and **Tie it to…** ties any of them to a project or a contact ([What you keep](#tasks-and-events)). A new rule's card still shows a few choices greyed, with "(later)": a message said to be spam, a message's folder and what your spam filter says of it as conditions, never giving a message a topic, tying a message to its task, leaving a mailing list, a task's first estimate, joining a movement to the one it tells of, a busy stretch among the clock's moments. None of them is scheduled: what Sioul does there stays in its own module, as rows of the table marked ↗ ([The table](#the-list)).

## In short {#in-short}

A rule says what Sioul does when something happens, in one sentence: "When a message arrives from impots.example with “avis” in its subject: tie it to the project Taxes 2025." The **Rules** page, in the bar with Accounts and Settings at the foot of the places, holds them all in one table, under one sentence saying what rules do: a row per rule, its columns **On**, **When** (what happens), **If** (its conditions), **Then** (what it does) and a mark. A row opens its card, where the rule is turned on or off, changed, duplicated or removed, and says what it did lately. Several rows chosen at once are turned on or off, duplicated or removed together. **Add a rule…**, or **New ▾ ▸ A rule** from any page, opens a new rule's card: it asks first what happens, on any object, and offers the presets that fill it in.

A rule acts on what comes after it is saved, never on what was there before. Each thing it does is said once in the status line, with **Undo** for what can be put back: what a rule does on a message's server, and an automatic reply, are the exceptions ([Protected by default](#what-is-protected)).

<figure markdown="span">
  [![The Rules page on a computer: the places on the left, Rules chosen in the bar at their foot, after Accounts; the page's name, one sentence saying what rules do, the line "nine older settings can become rules." with See what changes and Convert, Add a rule…, the search and the two lists, then the table: On, When, If, Then and Mark, a row per rule, those kept in their own place marked ↗ and the presets Sioul runs marked ★.](../assets/screens/rules-page.png){ loading=lazy }](../assets/screens/rules-page.png "Open the picture at full size")
  <figcaption>The Rules page, opened from the bar with Accounts and Settings.</figcaption>
</figure>

<figure markdown="span">
  [![The Rules page at a phone's width: its name and its sentence, Add a rule…, the search, the two lists and the sort, then each rule on two lines, its switch, what happens, its conditions and what it does.](../assets/screens/rules-page-phone.png){ width="320" loading=lazy }](../assets/screens/rules-page-phone.png "Open the picture at full size")
  <figcaption>The same page on a phone.</figcaption>
</figure>

## Rules at a glance {#at-a-glance}

Read each row from left to right: what can happen, what a rule can test, what it can do, and how what it did comes back.

<div class="sioul-wide-table" markdown>

| When: what can happen | If: what it can test | Then: what it can do | How it comes back |
|---|---|---|---|
| **What others send you**: a message arrives or one of yours is sent; a paper letter is scanned or read; a text arrives or is sent; a call comes in, is missed or answered | who wrote, when something proves it; the subject and the words; what Sioul recognises (a bill, a code…); its project; what now is for; for a call or a text, who it is with, its day and time | tie it to a project or a contact; make a task; give a message a topic; keep an attachment or a letter as a paper; tell you; after a call, a task to call back | **Undo**, while nothing changed it since |
| **A message, on its server** | the same, at each fetch, never on mail already here | move it, archive it, put it with spam, mark it read, flag it, give it a keyword | **no Undo**, as filters never had one: put it back in Mail |
| **A message, on its server** | the same | move it to the trash | **Undo** on the device that acted; nothing is deleted for good |
| **A message, on its server** | the same, and never a list, a robot, a newsletter or spam | send an automatic reply, off until you turn it on | **cannot be recalled** once sent |
| **What you keep**: a task, an appointment, a note, a contact, a paper, a bookmark, a project | its title, list or calendar, project, tags, dates, people… | change it (a date, a tag, a list, a step, a category, a group, a folder); make a task or an appointment; tie it; tell you | **Undo**, while nothing changed it since |
| **Money**: a money movement, an invoice you issued, a contract, a supply | which way, the amount, who, its budget, where it stands; a supply under its threshold | plan a movement, say two are the same, place it in a budget, note a contract, count a supply, make the task to buy more | **Undo**; a record, never a payment |
| **The moments**: a moment of your day begins, a new day comes; a site sends a notification or offers a file | which moment, the day, the time; the site, its words, the file | tell you; keep a site's file as a paper | a notice has nothing to take back; a paper: **Undo** |

</div>

**Never, whatever the rule**: sending anything but that automatic reply, paying, deleting for good, changing a setting, another rule, health, a meeting with other guests, or a list or calendar you may only read. **Do-not-disturb and a paused series** are states kept alike on every device, not acts: your own press undoes them. **An AI agent's rules** are saved off, act only within projects open to agents, and never act on a message's server, send a reply, start from a call, or change what reaches you.

## Protected by default {#what-is-protected}

- **A rule never sends** a message or a text, apart from the automatic reply you turn on yourself ([Mail on its server](#on-the-server)); it **never moves money** (a payment it counts is a record of yours, not a payment), **never deletes anything for good** (the most it does is put an arriving message in its address's Trash), never changes a meeting that has other guests, nor a list or a calendar you may only read, never acts on health, and never changes a setting or another rule. The editor does not offer these; a rule written by hand that asks for one is refused, and says so.
- **How what it did comes back** depends on where it acted:
    - **In Sioul and in your lists** (a task, an appointment, a tie, a tag, a paper kept, a movement planned, a supply counted…): **Undo**, in the status line and in the rule's history, puts it back as it was, as long as nothing changed it since.
    - **On a message's server**: a message moved, archived, put with spam, marked read, flagged or given a keyword has no **Undo**, as Mail's filters never had one; it stays where the rule put it, and you move it back or unmark it in Mail, as any message. **Move it to the trash** is not a deletion: the server keeps the message in its Trash, and the status line's **Undo**, on the device that acted, brings it back to the inbox while it is still there.
    - **An automatic reply cannot be recalled** once sent. It is off until you turn it on, never answers mail already here, and answers a person at most once a period.
    - **Do-not-disturb and a paused series** are states, not acts: no **Undo** in a rule's history; your own press stands ([Presets](#presets)).
- **An AI agent's rules are narrower still.** A rule an agent writes is saved off and marked as the agent's, until you turn it on in the table. It must hold to projects open to agents (a condition "project is …" joined to every other one), and stops when you close them. It can never act on a message's server, put mail in the trash, send an automatic reply, start from a call, or change what reaches you (mail marked, moved or hidden, calls, do-not-disturb, pauses): Sioul refuses such a rule when the agent writes it, and checks it again at every run. An agent never turns a rule on, and never changes or turns off a rule of yours ([Using an AI agent](ai-agent.md#what-an-agent-can-prepare)).
- **A rule about mail sees only what the Porch lets in**: never what it set aside as dangerous, a stranger's mail waiting in the screener, mail nothing proves the sender of, what your spam filter holds, nor what lies in spam or the trash. A condition on a message's sender holds only for a sender something proves (its server's signature, your own address book): anyone can write "From: your bank" in a message.
- **Once, on every device**: what a rule makes carries a mark worked out from the rule and the message, so that your phone and your computer, both seeing the same message, make it once.
- **Nothing to review**: a rule acts, or it is off. What it did comes back as said above, and **Not for this one** keeps it away from that thing for good.
- **No loop**: a rule never acts on what it made itself, and a chain of rules (one acting on what another made) stops at three steps.

## When rules do not act {#when-rules-do-not-run}

- **An account's first fetch on a device**: the first time a device fetches an account's inbox, it brings the last days of mail (14 by default), and no rule acts on them; nor do a project's routes make tasks of them.
- **What came before the rule**: a rule acts on mail that reached your provider after it was saved, changed or turned on again.
- **Mail fetched more than a week after it arrived**: a message that reaches a device more than 7 days after it reached your provider (a device offline for weeks, a folder fetched late) is left alone. A task or an event is the same: what happened to it more than 7 days ago starts no rule. A paper's renewal and a contract's notice are the exception: they last until their end, and are told while they last.
- **The look back over the last 30 days writes nothing**: a rule's card shows what it would have done with the mail of the last 30 days, and does none of it. Only **Also for these messages, once each**, ticked before **Save**, acts on them, once each, and never where a rule doing the same acted already.

## The table {#the-list}

Each rule is a row. Press a column's head to sort the table by it, and again to turn the order round; by default it is sorted by what happens, then by the conditions, then by what it does. The search field above finds rules by any of their words, accents and capitals aside, and two lists narrow them to one kind of "when" (**Whatever happens**, **When a message arrives**…) and one kind of "then" (**Whatever it does**, **tie it to a project**…). On a phone, each row folds into two lines: its switch, what happens and its mark, then its conditions → what it does; the column it is sorted by is chosen in a list, with ▲ or ▼ to turn the order round.

**With the keyboard**, no letter does anything, whatever your keyboard's layout: Tab goes from the search to the two lists, the columns' heads and the table; in the table, ↑ and ↓ move from row to row (↑ from the first row goes back to the search), Home and End go to the first and the last, Page Up and Page Down by ten; Enter opens the row's card, Space turns its rule on or off, Delete removes it (with **Undo**), and the Menu key or Shift+F10 opens its menu. **Add a rule…** and every button answer Enter as well as Space.

**A row's menu**, opened by a right click, a long press on a phone, or the keys above: **Open**, **Turn on** or **Turn off**, **Duplicate** (the copy opens as a new rule, to change before saving) and **Remove** (with **Undo**). A preset's row is turned off, never removed. So a rule is made, read, changed and removed from the table alone.

### Several at once {#several-at-once}

Choose several rows, then act on them together:

- **On a computer**: Shift with ↑ or ↓, or a click with Shift, chooses every row from the last one chosen; Ctrl with Space, or a click with Ctrl, chooses one more (or lets it go); Ctrl with ↑ or ↓ moves without choosing; Escape chooses none.
- **On a phone**: tick the box at the start of a row; while some are ticked, a tap on a row ticks it too, instead of opening it.

A bar then says how many are chosen, with **Turn on**, **Turn off**, **Duplicate**, **Remove** and **Choose none**. Turning several on or off is one change, said once, with one **Undo**. **Duplicate** copies your rules at once, each copy off until you change it, so that it never acts twice beside its original. **Remove** asks once, then one **Undo** puts them all back as they were (a project's route a removed rule did the work of comes back with it). A preset's row can be chosen to turn it off, never removed: a line under the bar says so. A rule kept in its own place (↗) is never chosen.

**The switch** turns a rule off without removing it: off, it stays in the table and does nothing, until you turn it on again. On a computer the table takes the page's whole width, and the When column only the room its words need.

**The mark column**:

- **★** a rule exactly as its preset has it;
- **☆** a rule made from a preset and changed since; its card offers **Put back as the preset has it**;
- **=** a rule that does exactly what another rule does: it does nothing more, Sioul runs the other one, and a line under its row says so (see [Twins](#twins));
- **↗** a rule kept in its own place (below): its row opens that place.

**A rule's card** opens from its row: the rule in one sentence, **This rule is on** (its switch, the same as its row's, acting at once), its **When** and **Then** to change, what it would have done in the last 30 days, and **What it did lately**: its last five acts, each with when it was and as it stands now: done, with **Undo** when the rule wrote it (put back as it was, as long as nothing changed it since); taken back; left as it was, because it had changed; taken out, because the antivirus refused its file. What a rule did on a message's server has no **Undo** there: a sent reply cannot be taken back, and mail a rule put in the trash comes back with the status line's **Undo** on the device that acted. What the rule could not do yet (a notice the moment did not allow) waits, tried again within the week, with **Not for this one**, which leaves that message alone for good. At the card's foot: **Remove** (at once, with **Undo** in the status line for a moment), **Duplicate** (the copy opens as a new rule, to change before saving), **Put back as the preset has it** where the mark is ☆, then **Cancel** and **Save**. **Save** replaces the rule in its place, said once in the status line with **Undo**, which puts it back as it was; it acts from then on, and what it did before stays in its history. The change reaches your other devices as any change of the table does; when two devices change the same rule at once, both end with the same one. A rule a newer version of Sioul wrote is shown only, and asked about before it is removed, since nothing here can put it back.

The rules that already exist elsewhere in Sioul are rows of the same table, said the same way and marked ↗, so that everything that happens by itself is in one place:

- **a project's routes**, and those that make a task of each message, kept on the project's page;
- **a budget's mail rules**, the mail that becomes a line of a budget;
- **Mail's filters**, kept in Mail ⚙ ▸ Filters, where their order is kept too;
- **a topic's senders**, "Always this topic for this sender", kept in Mail ⚙ ▸ Topics.
- **Sioul's own behaviours kept in their module**: what Sioul does by itself its own way, each said as a rule (the plan that fills your days, the spam filter's moves, new mail told, a repeating task's next turn, an event's reminder…). One with a switch shows it, greyed, and its row opens that setting; one without is always on, part of Sioul, and its row opens nothing, or its details where it has some. Two have their switch on their own row, on until you turn it off: **a bigger task is done with its last step** and **an appointment over sets its preparation aside**.

Their switch shows whether they are on, greyed: it is turned where they are kept. Their row opens the place that keeps them, where they are changed as before and run as before. Nothing of them is copied into the table.

### Twins {#twins}

Two rules that do exactly the same thing (the same "when", the same "then") are twins: only the first acts, and the other is marked **=**, with a line under its row. Sioul never removes a rule of yours by itself; remove a twin from its card, or all of them at once at the command line: `sioul rules twins --dry-run` lists each twin with the rule that stays, and `sioul rules twins` removes them. Twins came from converting older settings on two devices at nearly the same moment with a version before this one; converting now gives the same rules on every device.

## Older settings become rules {#older-settings}

When some of your settings do what a rule does (a project's routes and the tasks they make, a topic's "Always this topic for this sender", a rule an older version saved), the table says it in one line: "3 older settings can become rules", with **See what changes** and **Convert**. **See what changes** lists, in the table's own sentences, what each becomes, and what stays where it is and why: Mail's filters stay in Mail ⚙ ▸ Filters, run at each fetch in their order, until every device that shares your rules runs this version, when they become rules by themselves ([Mail on its server](#on-the-server)); a budget's mail rules stay with their budget until a rule can plan a payment; "Never this topic" stays in Mail ⚙ ▸ Topics. **Convert** does it all at once, with one **Undo**. Each converted rule does exactly what its setting did: a route's task keeps the route's identity, so that a device still on an older version, which goes on using the setting, and this one make one task, never two. `sioul rules migrate --dry-run` says the same at the command line, and `sioul rules migrate` converts. Once converted, the rule is the only one that acts: the route stays on its project's page, read-only, for your devices on an older version (which show the converted rules as "made by a newer Sioul"), and removing the rule takes the route away too, with one **Undo**.

## Making a rule {#making-a-rule}

A rule starts in one of two ways:

- **From the Rules page**: **Add a rule…** in the table, or **New ▾ ▸ A rule** (Ctrl+N) from any page, opens a new rule's card. It starts generic, with nothing about mail in it until you choose mail, and offers two starts: a preset, or what happens.
- **From a message**: its own menu's **Make a rule from this…** opens the card with its "when" filled in from that message (see [From a message](#from-a-message)).

On a new rule's card:

- **Start from a preset** (see [Presets](#presets)): on a computer, a table of the presets, its name, **When** (what happens), **Then** (what it does) and **★** when it is done already (its own row in the table is on, or one of your rules does exactly that); press a column's head to sort by it. On a phone, a list to choose one from. Picking one fills the whole card, which you change before saving.
- **Or say what happens.** The things a rule can watch, under four headings: **What others send you** (a message, a call…), **What you keep** (a task, an event…), **Money**, and **The moments**. What comes in a later version is greyed, with "(later)". Choose one, then what happens to it (a message arrives; a task is made, is done…). On a phone, the things give way to what can happen to the one chosen, with **Other things** to go back. With the keyboard: ↑ and ↓ move through them, → goes to what can happen, ← back, Enter chooses. Once a message is the thing chosen, a folded line at the card's foot offers to **start from a message of the last 30 days** instead: one found by a few words of its subject or sender (mail the Porch set aside is not among them) fills the card as **Make a rule from this…** does.

Once what happens is chosen, the card is the rule's, with one condition on that thing's first field to fill in, and its two parts. A rule about what others send you (a message, a call) needs at least one condition; a rule about what you keep may have none: "When a task is done, tell me" is a whole rule.

- **When**: what is watched and what happens to it (a message arrives, or one you wrote is sent; a task is made, done or comes due; an event is made, moves or is over; a call comes in, is missed, is answered, or leaves a voicemail), then its conditions. Each condition is what it reads (its sender's domain, its subject, what Sioul recognises in it, its project…), how it compares (is, contains, has the words…) and a value, whose field follows what it is: words separated by commas, a domain, a project, a topic, a kind of attachment, days, a time. With two conditions or more, **Every condition holds** or **One of them is enough**.
- **Then**: what it does, listed under four headings: **To this thing**, **Make from it**, **Tie it**, **Tell me**. For a message: tie the message to a project, make a task from a model, give it a topic, tell you, keep its attachments in Papers, fold a site's notice into its site's row, file a sign-in notice with its code, say a delivery report on the message you sent; after a message you sent from a task, mark that task done; after a call, call them back. Only what can follow the "when" is offered. Each detail is either chosen here or taken from the message ("its subject", "its project"); left unset, a line says what happens without it ("Unless you choose: its PDFs"). What comes in a later version is in the lists, greyed, with "(later)". Keeping attachments in Papers asks which (its PDFs come first), the paper's type, its name, where `{sender}`, `{month}`, `{year}`, `{subject}` or `{file}` stand for the message's own, and whom it is for; each file is kept once and tied to its message. Where an antivirus can be asked, it reads the file first, and a file it refuses is taken out; on a phone, or a computer without one, the paper says "Not checked by an antivirus" until a device with one reads it.

<figure markdown="span">
  [![A new rule's card on a computer, filled in: When a message arrives, its sender's domain is tax-office.example.org and its subject contains “notice”; Then tie it to the project Income tax 2026; above, the rule as one sentence; below, what it would have done in the last 30 days.](../assets/screens/rules-editor-example.png){ loading=lazy }](../assets/screens/rules-editor-example.png "Open the picture at full size")
  <figcaption>A rule made in the card: the tax office's notices join their project.</figcaption>
</figure>

Above the two parts, the rule reads as one sentence as you change it, the same sentence the table and the status line will say. Under them, **What it would have done in the last 30 days**: how many messages, the first few by their day, sender and subject, and what it would have done with each. **Also for these messages, once each** is unticked: tick it, and saving does it for them too. **Save** keeps the rule; it acts from then on.

## What Sioul recognises in a message {#kinds}

A condition can read what a message is: a code, a bill, an order, a payment made or received, a newsletter, and also **a payment refused**, **someone signed in** to your account, **something waits for you on a site**, **a parcel**, **a message not delivered**, **a renewal**. Each is recognised by words of its subject or its first lines (a delivery report by its own shape too), and those words are yours to change in **Settings ▸ Words ▸ What a message is**: a newsletter that speaks of unpaid bills is never taken for a refused payment of yours.

## What you keep {#tasks-and-events}

A rule can start from what you keep yourself, each with what can happen to it:

- **A task** is made, is done, comes due, is put off (its date asked moved later), changes, is set aside, has its last step done, or is removed. Its conditions read its title's words, its list, its project, its tags, its contact, whether it holds a draft, what it is for (work, admin, leisure, personal), its type, its priority, its estimate, what it takes, whether it has a date asked or comes back, its place, whether its time is billed, its notes' words, and whether it plans supplies.
- **An appointment** is made, moves, starts soon (a quarter of an hour before), is over, is cancelled, changes, or is removed. Its conditions read its title, its calendar, its project, its guests, its place, its category, whether it lasts the whole day or is to be confirmed, its contact.
- **A note** is made, changes, has a box ticked, or is removed. Its conditions read its title, its folder, its tags, and whether its header ties it to something.
- **A contact** is added, changes, has a birthday within a week, or is removed. Its conditions read its name, its organisation, its groups, its address book, whether it has an email address or a phone number, its address.

What can follow:

- **On a task**: set its date asked (so many working days later), give it a tag, move it to another list, add a step, set it aside, mark it done. The task is the one that triggered the rule, else the tasks tied to what did ("When a message from the town hall arrives: mark done the task tied to it").
- **On an appointment**: make one (in a calendar you have, at a time you say, or for the whole day), move it by some minutes, give it a category; again the one that triggered the rule, else those tied to it.
- **On a note**: give it a tag, written in its header; its text is never touched.
- **On a contact**: add it to a group.
- **Tie it to…**, after anything: the thing that triggered the rule tied to a project or a contact, the one you name, or the one found from it (its project, its sender's card, its contact). A note's tie is written in its header, as one you write yourself.
- **Tell me**, or **make a task from a model**, after anything ("When an appointment with the dentist is over: make a task 'Book the next one'").

<figure markdown="span">
  [![What a rule can do after a note's box is ticked, under four headings: To this thing (give it a tag, then what can be done to a task or an appointment tied to it), Make from it (a task from a model, a step, an appointment), Tie it (tie it to…), Tell me; what comes later greyed.](../assets/screens/rules-then-groups.png){ loading=lazy }](../assets/screens/rules-then-groups.png "Open the picture at full size")
  <figcaption>After a note's box is ticked: what can follow, under its four headings.</figcaption>
</figure>

Each acts once on each thing, on whichever device sees it first. A move, a change, a ticked box is one of its own, so the next one acts again. A rule never acts on what it changed itself: its own tag on a task is not "a change". The first time a rule looks at notes or contacts, it only notes what is there. A repeating task is never "done" (it moves to its next turn), and a repeating event is read by its first time. A meeting with other guests is never moved or changed, a list, calendar or address book you may only read is never written, and a contact is never made, renamed or removed by a rule: the rule says why, once, and waits. The pharmacy and renewal errands the Health page makes for you, their steps and their appointments are never read by a rule: no condition, no notice, no change.

## Papers, letters and sites {#papers-letters-sites}

A rule can also start from your papers, your paper letters, your contracts and your sites:

- **A paper** is kept, is due for renewal soon (from the day renewing starts, by its type: three months before an identity card ends, four before a residence permit, one before an insurance), comes to its end, changes, or is removed. Its conditions read its type, its family (identity, health, home…), whom it is for, its name, whether it has a file and a day it holds until.
- **A paper letter** is scanned, is read, has its date asked within a week, changes, or is removed. Its conditions read its sender, what it is (a formal notice, a tax notice, a bill…), the amount it states, whether it asks something by a date, came registered or gives your reference, whom it is for, its project.
- **A contract** nears its last day of notice (two weeks before). Its conditions read its name and whom it is with.
- **A site** sends a notification, or offers a file. Its conditions read the site, its type (a personal space, a chat…), what it is for, the notification's title and words, the file's name and type.

What can follow:

- **Keep it as a paper**, after a letter or a site's file: the file goes through your antivirus first, as an attachment does; a file it refuses is never kept, and the rule never tries it again. Where no antivirus can be asked (a phone), the paper is marked "Not checked by an antivirus" until a computer with one reads it. Its type and name are the rule's, else guessed from the file and the letter. A file already in Papers is tied, never kept twice.
- **Say whom it is for**, on a paper that names nobody yet; never over a name you wrote.
- **Tie it to a project**, on a letter: when it has none, or when it was just scanned or read (then the project was Sioul's guess); never over a project you chose.
- **Make a task from a model**, after a letter: the task carries the date the letter asks, unless the rule says its own days.

Three presets come with them. **A paper to renew is told** and **a contract's notice is told** are on, as the reminders did before: once this device runs them, each renewal and each notice is told once, by the rule, and what began before stays the reminders'. A device still on a version before rules over papers tells renewals by its reminders: until every one of your devices is updated, a renewal may be told once there and once here, each on its own screen; that ends when every device is updated. A renewal that began before Sioul knew it (a paper's end typed in late, a contract noted with its window already open, a device off for weeks) is told at once, while there is still time. **A site's file is kept as a paper** is off until you turn it on: it keeps the files your secure mailboxes offer, after you chose where the file goes on the card, and after the antivirus. Reading a scan into a letter stays the Letters page's own.

## Money, invoices and supplies {#money-invoices-supplies}

A rule can also start from your money, your invoices and your supplies. Each is yours: no condition needed.

- **A money movement** appears (a line of your bank's, taken in), is done (the bank's line came for what was planned or announced), did not leave on its day, or comes to its day (planned or announced). Its conditions read which way it goes (in, out, between your accounts), its amount, its label, who it is with, its budget, its account, where it stands (planned, announced, not final, done, not seen), what it is for.
- **An invoice you issued** is issued, is paid in part, is paid, or comes due while unpaid. Its conditions read where it stands, its client, its project, its total, its series, whether it is an invoice or a credit note. An invoice for a client whose file holds a health mark gives a rule neither its client nor its total, and is named by its number alone.
- **A contract** also renews, and comes to its end.
- **A supply** runs low (what is free of it at or under its threshold), or comes in. Its conditions read its name, its category, what it is for, its project.

What can follow:

- **Plan a movement**, after anything (an invoice issued, a message about money): a planned line in the budget you name, money in or out, of the amount you say or the one it states, on its day. A record of yours, never a payment.
- **Say it is the same as one planned**, after a movement: joined to the nearest movement planned in the budget you name, within a week, of the same amount. One you said is "Not the same" is never joined, and Undo leaves a join you made since.
- **Place it in a budget**, after a movement: only one no budget holds yet, or that its account's budget holds by default; never over a place you chose.
- **Note a contract** for a recurring payment, after one of its movements.
- **Take out what a task used**, **say what a task to buy more brought**, and **make the task to buy more**, around a supply.

A rule never pays, never moves money and never changes what your bank's lines say: the bank's amount stays as it came. Each act is said once, with **Undo**, which puts back what the rule did only while it is as the rule left it.

Three presets come with them, each on until you turn it off: **an invoice that comes due is told** on its due day while unpaid; **a finished task's supplies are taken out** of your stock; **a task to buy more is made** when a supply runs low, once. The supplies' two use the same marks as the Supplies page did, so that a device still on a version before this one and this one never take out a supply twice nor make two tasks. Reading mail about money into your budgets, joining it to your bank's lines and the books' thresholds stay with the money's own pages.

## Texts, the clock, bookmarks and projects {#phones-and-moments}

A rule can also start from your phones' texts, from the moments of your day, from your bookmarks and from your projects.

- **A text** arrives, or you send one. Its conditions read who it is with (their card, their number, whom they are for you, as a call's), its words, whether it carries a picture, the SIM it came by, the phone, its day, its day of the week, its time. Texts come from others: a rule about them asks at least one condition. A sender written as a name or a short code can be written by anyone, so it reads as nobody: no card, no number, no circle. A text kept by two phones (after moving to a new phone) is one text: a rule acts on it once, whatever device reads it first. Nothing sends a text: a rule tells you, or makes a task from a model.
- **The clock**: a moment of your day begins (work, your own admin, leisure, a meal, the night or a nap, a pause), or a new day comes. Its conditions read which moment, the day of the week, the time it begins. What each moment is comes from your hours and Health's meals and nights, as everywhere in Sioul. A rule on the clock tells you; nothing it says reaches you during a pause or a do-not-disturb: it waits, and comes once the moment lets it. It never makes a task: repeating tasks do that.
- **A bookmark** is added, changes, or is removed. Its conditions read its title, its folder, its categories, its site or its file's name, whether it is a page or a file, its project. A rule can **give it a category**, or **file it in a folder** of yours while it is in none: never over a folder you chose, and never a folder that does not exist yet.
- **A project** is made, or changes state (open, waiting, closed). Its conditions read what it is (work for a client, or your own), whom it is for, what it is for, where it stands. **Tie it to…** ties anything to a project, as before.

Do-not-disturb keeps its own place, in What reaches you: it is the state of all your devices at once, by the reasons you left on, not something one device does once.

## Mail on its server {#on-the-server}

A rule can act on a message on its server, as Mail's filters did: **move it to a folder**, **archive it**, **put it with spam**, **mark it read**, **flag it**, **give it a keyword**, **move it to the trash**, or **send an automatic reply**. These act when a message arrives, after each fetch, on whichever of your devices fetches it first; your other devices then leave it alone. They act in the table's order, and the first that moves a message decides where it goes; **Then stop** on one keeps the later ones from being asked. They never act on mail already here: "also for the last 30 days" is not offered for them.

- **Move it to the trash** puts the message in its address's Trash, where the server keeps it: nothing is deleted for good. It never touches mail the Porch holds (set aside, from a stranger in the screener, caught as spam, from a sender nothing proves, or already in the junk or the trash). The status line says it, with **Undo**, which puts the messages back in the inbox while they are still where the rule left them; on Gmail, they come back without their other labels, which Gmail removes from a message in the Trash. Sioul never makes a folder on a server: when an address has no Trash (nor a spam folder, nor an archive, for those actions), the status line says so and the message stays in the inbox.
- **Send an automatic reply** answers from the address the message came to, with your text, or Sioul's own, which says the day you are back. Your text can hold `{name}` (your name on that address), `{back}` (the day you are back), `{until}` (your last day off), `{sender}` and `{subject}`. It never answers mail the Porch holds, a robot, a mailing list, a newsletter, spam, your own addresses, or mail where the address it came to is not among the recipients you see, so that no one learns an address they did not write to. A person gets one reply in a period of 7 days (or the number of days the rule says), whatever the rule and whichever device. It is sent by one device only, and only from a server that keeps keywords, which is how your devices agree on which one acts; on a server that keeps none, the status line says that no automatic reply goes from that address. With sharing on, the device that would answer first writes in your shared folder that it intends to answer that person, then waits about five minutes, so that your other devices can see it: the device that said so first answers, and the others leave that person alone. So a reply goes five to ten minutes after the message comes on a computer, and fifteen to thirty minutes on a phone, which fetches every fifteen minutes. A device that stops answering, or whose word is half an hour old, leaves that person to the next device. The rule's history says which device answered: **Handled on** and its name. A reply that could not be sent (a sending server that refuses, a wrong password) is said in the status line, with why, and in the rule's history; it is not tried again for that message. **A sent reply cannot be taken back.** It answers only when one of your devices fetches mail: with every device off, no one gets a reply, and a device that comes back during your days off answers the mail of the whole absence at once, one reply per person, perhaps days late. For an absence with every device off, your provider's own away message is surer.
- **Your days off**: a message's conditions can read what now is for, your days off among the moments. Your days off are those you entered and the holidays that count for you; another person's agenda does not count. The preset **Away: automatic reply to any message that is not a newsletter, while you are on days off** does that; it is off until you turn it on. You can also make a rule on typed dates ("the day it came is between …").

**Your filters become rules.** Once every device that shares your rules runs this version, your filters become rules of the table, in the same order, one rule per action, and keep acting on the server at each fetch. The status line says it once, and Mail ⚙ ▸ Filters then leads to the table, narrowed to messages. Until then they stay where they are, and your devices on an older version keep running them.

## From a message {#from-a-message}

On any message, in the reader's ⋮ menu or the Porch's row menu: **Make a rule from this…**. The editor opens with its "when" filled in from that message: its sender's domain, or its address when the domain is a webmail many people share or the sender is in your contacts (only when something proves the sender), what Sioul recognises in it (a code, a bill, an order…), its project if it has one. Choose what it does, look at what it would have done, and save. Mail the Porch holds (a stranger's, set aside, unproven, in spam or the trash) has no such entry, since rules never see it. **Make a task of mail like this…**, **Make it a filter…** and **Always this topic for this sender** stay where they are.

## Presets {#presets}

The presets are the rules that come with Sioul. There is no tab of their own: a new rule's card offers them first, as a table you sort by name, by what happens, by what it does, or by **★** (done already: its own row is on, or one of your rules does exactly that), and as a list on a phone. Each is a template: it fills the new rule's fields, which you change before saving; the preset itself never changes, and the rule remembers it, marked ★ in the table while it is as the preset has it, ☆ once changed. Those Sioul runs as rules are rows of the table, marked ★, each with its switch there, its one place; their card changes their details (the list a task goes to, the days asked, how it tells you), with **Undo**, on all your devices, and **Put back as the preset has it** undoes your changes. Change what one watches or what it does, or press **Duplicate** and save the copy, and it becomes a rule of your own in its place, marked ☆: the preset turns off, with **Undo**. Twelve run as rules, each on until you turn it off (and a thirteenth, the site's file kept as a paper, off until you turn it on): the two of calls (below); **a refused payment becomes a task** to pay again, due the next business day; **Send marks the task done** when the message was written from that task; **a sign-in notice is filed with its code**, which then shows alone on the Porch; **a site's notices fold into one row** per site on the Porch ("Two earlier notices of your bank are folded here."); **a delivery report is said on the message you sent**, which lists it; **a paper to renew is told** and **a contract's notice is told** ([Papers, letters and sites](#papers-letters-sites)); **an invoice that comes due is told**, **a finished task's supplies are taken out** and **a task to buy more is made** ([Money, invoices and supplies](#money-invoices-supplies)). What Sioul still does its own way (the codes told at once, the spam filter, the plan…) keeps its settings in the view it affects, and is a row of the table marked ↗ ([The table](#the-list)).

Four more hold on every device at once rather than act once, and their rows say so: **do-not-disturb during a pause or Free time** (on), **while you sleep** and **during a busy stretch** (off until you turn them on), whose switches stay in What reaches you ▸ Do-not-disturb, where their row leads ([Do not disturb on every device](notifications.md#do-not-disturb-on-every-device)); and **a series paused on holidays** (on). Turned off, no new session of your classes and clubs is paused; the sessions it already left out stay left out, and a device that has not been updated keeps pausing them. Every preset that replaces something Sioul did by itself is on, as it was: after an upgrade, one is off only where you had turned its old switch off. The away reply stays off until you want it.

## Calls {#calls}

A call of your phones is a thing of its own ([Calls](calls.md#call-card)), and a rule can start from it: **When a call is missed** (one of theirs nobody answered, or one of yours that did not reach them) or **is answered** (you spoke), with conditions on whom it was with (someone in your address books, their circle, their number), which way, whether it was answered, how long it lasted, its day and time, and the phone. What follows a missed call: **make a task to call them back** (one for each person, each new call's time added to it); what follows a call in which you spoke: **mark their task done**. What they did shows under the rule, with **Undo** for a task made or done. Two presets do this for you, on unless you turn them off: a missed call from someone you know makes "Call back …", and a call of yours that did not reach them "Call … again" (in the preset's card, tick which calls; it also leads to the voicemail threshold); the task is done once you spoke with them. Duplicate one to make your own with conditions of yours: saved, it runs in the preset's place, and the preset turns off (with Undo). A rule about calls runs on the phone that had the call, once, as it reads its history: your other devices never write the task again. A rule can also start when **a call comes in** (any call of theirs, once it ended) or when **a voicemail is left** (where your phone's voicemail app writes it in the call history), and **tell you** or **make a task from a model** after any of them, with someone in your address books or not. A task a rule makes of a call is kept from AI agents unless you let them see texts and calls (Settings ▸ AI agents), as the calls themselves are. Declining a call is your phone's screening's own, decided before it rings: it is set on each phone's card, under Calls ([Calls](calls.md)).

## Accessibility {#accessibility}

What exists: everything in the table and in a rule's card can be done with the keyboard alone (see [The table](#the-list)), and no letter key does anything there, whatever your keyboard's layout; on a phone, the table folds into two lines a row and the card's steps give way to one another; the table, its rows and switches, and the card's fields carry names for screen readers. The window's automated tests go through the table and make a rule with the keyboard alone, and lay the page out at a phone's width ([How Sioul is tested](testing.md#accessibility)).

What is not on record yet: no trial with assistive technologies (a screen reader, switch or voice control, magnification), nor with disabled users. Nothing more is claimed until there is one.

## Why it works this way {#why-it-works-this-way}

- **In the bar with Accounts and Settings.** Rules hold no thing of their own, only what Sioul does between your things, so they are not among the places of things; they are one step away at the foot of the places, right after Accounts, rather than inside the settings. What Sioul does by itself is at the heart of Sioul, not a preference.
- **Across standards, not inside one.** A mail filter moves a message inside your mailbox. A rule acts across: a call makes a task, a message goes to its project or brings its task. That is why a rule starts from any kind of thing, and why what it did in Sioul can be undone.
- **On your devices.** A service that runs your rules on its servers has to read your mail and know your contacts. Sioul runs them where your data already is, and what travels between your devices is sealed first.
- **A new rule asks what happens first, on anything.** Rules are not only about mail: starting from a card full of a message's fields made every rule look like a mail filter. Asking first what happens, on any thing Sioul keeps, then showing that thing's own fields, keeps the card short and lets new kinds of things join the list by declaring what can happen to them.
- **Every thing declares itself.** Each kind of thing says what can happen to it, what can be read on it and what can be done to it, with its Undo; the same piece of Sioul runs every rule on every kind. A kind added to Sioul appears in a new rule's card by declaring itself, with nothing written for it in the card.
- **What you keep needs no condition.** "Any message" would touch hundreds a day; "any task done" is yours, and few. So a rule about mail or calls asks at least one condition, and a rule about what you keep asks none.
- **A rule never mistakes its own work for yours.** What it changed is remembered as it left it, so its own change never starts another rule, while a change of yours does.
- **Several at once, one Undo.** Turning off or removing a dozen rules one by one is a dozen chances to slip; one choice, one question, one Undo is one.
- **A table you can sort and search.** Rules grow in number; a table with one row each, sorted by what happens or by what it does, and a search over their words, finds one rule among dozens without reading them all. A row opens a card, where everything about one rule is, so that the table itself stays calm.
- **Presets fill a rule; they are not a second list.** A second tab of presets showed the same kind of thing twice. A preset is now what it is, a starting point: it fills a new rule, and the mark says whether a rule still is what its preset says.
- **One list instead of six places.** Before rules, "when such mail comes, do that" was said in six places, each with its own way of saying "which mail" (a project's routes, a budget's mail rules, Mail's filters, a topic's senders, the routes that make tasks, the money read from mail). One list, one sentence for each, shows the whole truth of what happens by itself; the places that kept them still keep them until every one of your devices knows rules.
- **One sentence per rule.** A rule you can read aloud is a rule you can check. The same words in the table, the editor and the status line mean nothing is said two ways.
- **One action per rule.** One thing happens, one thing is done, one Undo. Rules that share a "when" are shown together, so that "When a message from your phone company brings a bill" reads once above everything it does.
- **From now on, with the past shown first.** A rule that acted on years of mail at once would surprise you; showing what it would have done in the last 30 days, and leaving the choice unticked, keeps the surprise on your side.
- **Made to converge, not to fire.** A rule is checked as a state to reach (for each message that matches, its result exists), so that a device that was asleep catches up, and two devices never do it twice.
- **A rule changed is the same rule.** Its history, its Undo and what it did stay with it; it acts from the moment it changed, as a new rule would. A rule a newer version needs says so in its own line, so that an older Sioul on another device keeps it as written and never runs it, rather than switching it off.
- **Two suggested rules are on.** A refused payment that waited six months unseen, and tasks left open after their message was sent, are what costs most; a task to pay again and a task closed are each one press from Undo, so they are on, never asked.
- **A sign-in notice is never hidden.** It may be the only sign that someone else used a code you typed into a fake page: it is shown with the code before it, each saying the other, never folded under it.
- **A delivery report is the one held message a rule may read.** Your provider's reports come from addresses you never let in, so the screener holds them; when something proves who sent one, it is said on the message you sent (a tie, nothing else), and a forged one never is. That message then reads **Not delivered** in the lists and on the message itself, and those words open the report. A report that only says delivery is delayed is no failure: the message may still arrive, and it stays unmarked.
- **A move is seen by each device.** Each device remembers the start it saw of each event; what a move makes is named from the move, so that two devices seeing it act once.
- **A file is checked before it is kept.** A scan or a site's file kept as a paper goes through the antivirus first, as an attachment does; where none can be asked, the paper says so until a device with one reads it. A file refused is never kept, and never tried again.
- **Renewal told when renewing starts, by the paper's type.** An identity card or a passport takes weeks to get an appointment and make; a residence permit is asked from four months before it ends; a protection measure's review must be asked of the judge before its end, or it lapses (service-public.gouv.fr F2120). So each type has its own lead, and the notice comes on the first day it is useful, once.
- **A notice moved into the rules is told once.** The renewal and notice reminders now run as rules; what the reminders told before this device ran them is never told again, so moving them changes nothing you see.
- **A letter's project is yours once you chose it.** The project Sioul guessed from a letter's words may be corrected by a rule; one you chose never is.
- **A site's file asks you where it goes first.** A file a site offers may be anything; the card asks where it goes, and only then can a rule keep it as a paper too, which is why that preset is off until you want it.
- **A rule keeps your accounts, it never pays.** Planning a movement, saying two are the same, placing one in a budget are records of yours, each with its Undo; paying, sending an invoice or saying it paid stay yours, and your bank's lines are read, never written, so the amount the bank gave is the amount you see.
- **A planned line is written once.** Its mark comes from the rule and what triggered it, so your phone and your computer, acting at the same moment, write one line, and the second finds it.
- **An invoice for a client with a health mark is named by its number.** Its client and its lines are health: no rule reads them, no notice quotes them, no AI agent sees the invoice.
- **A text is the same text on every device.** It is named by what it is (its people, its words, its second), never by the phone that holds it, so moving to a new phone or reading it on a computer never makes a rule act twice.
- **A sender's name proves nothing.** Anyone can send a text under a name or a short code; only a whole phone number is read as someone, as a hidden number is no one for a call.
- **A moment's rule waits for the moment.** A pause and a do-not-disturb hold every notice of the rules, so a rule about the clock cannot be a way around them.
- **Do-not-disturb and a paused series are states, not acts.** They hold on every device at once, worked out alike by each from your reasons and your presses; nothing is recorded, so a rule's history offers no Undo for them: your own press is the undo. Their switches stay where you set them, one place each.
- **The latest act wins.** A press of yours stands: do-not-disturb ended by hand during a pause stays off until the next pause, and a session of a series you put back stays put back. A rule's Undo acts only while things are as the rule left them, and a rule never says its state again until its next start.
- **Presets that replace what Sioul did are on.** Moving a behaviour into the rules must change nothing you see: what ran by itself still runs, and what you had turned off stays off.
- **A rule never makes a folder.** Filing a bookmark goes into a folder you made; one you chose for a bookmark is never changed.
- **What Sioul decides counts until you correct it.** No queue of suggestions to approve: a rule acts, and its Undo, wherever it can take back, and **Not for this one** are one press away.
- **On the server, as filters were.** Moving, marking, the trash and a reply act on a message on its server, as it arrives, once, from one device: the same way filters always did, so a filter becomes a rule that acts as it did, with one difference on purpose: a rule never puts in the trash mail the Porch holds. Rules that act on the server never act on mail already here: an automatic reply sent to last month's mail could not be taken back.
- **One device answers, and it says so first.** Two of your devices that fetch mail from the same person within the same few minutes could each answer them. So before answering, a device writes in your shared folder which person it intends to answer, and waits long enough for your other devices to see it; the one that said so first answers, the others leave that person alone. Your shared folder is a folder, not a referee: those few minutes of waiting are what let your devices agree through it. A device asleep or offline never holds the others back for more than half an hour.
- **An automatic reply follows the standard for them** (RFC 3834): it answers a person, not a robot or a list, at most once in several days, says it is automatic, and marks itself so that other automatic replies do not answer it. Newsletters and spam are never answered either: a reply tells their sender that your address reads mail.
