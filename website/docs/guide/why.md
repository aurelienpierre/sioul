---
description: Why Sioul works this way - whom it is made for, what gets through to you and when, your devices following the same rules, a filter that learns what can wait, your letters back in your mail, sealed, the day around your needs, the links Sioul keeps, your people, working for yourself, and an act of care.
---

# Why Sioul works this way {#why}

The home page says the thesis and the four rules; this page says what follows from them, and for whom.

## Not an ecosystem {#not-an-ecosystem}

**It is not an ecosystem: it is a binding interface between open standards.** Your mail stays on its IMAP server, your agendas and tasks on CalDAV, your contacts on CardDAV, your files on WebDAV or any drive, your notes in Markdown, your sealed mail in OpenPGP, your passwords in Bitwarden, your security keys on WebAuthn and FIDO2. Sioul binds them through the links it keeps between the things they hold (a message, its task, its appointment, the person who wrote; from any of them, **See them all** opens its network graph, [Ties](ties.md)), and the people around you are never trapped in it: they keep their own standard tools. A parent brings the school timetable from Skolengo into a CalDAV calendar shared with the other parent, who reads it and adds to it with DAVx⁵, Thunderbird or Nextcloud, without Sioul. Planity's bookings become a calendar and an address book, GitHub's issues a task list, the same way. Sioul's mail filters sort your mail on the IMAP server itself, so that any other mail program finds it sorted. The rules are automation on top of those links: when something happens, they act across the boundaries between standards, a missed call making a task in a CalDAV list, a message read over IMAP going to its project ([Rules](rules.md)). What opens each kind of data without Sioul: [Your admin stays usable without Sioul](without-sioul.md).

## Who it is for {#who-it-is-for}

**It is made for the people who need it most, from research rather than taste.** Sioul is designed for the people for whom admin costs most, whose energy or thinking is limited or changes from day to day: neurodivergent people, including autistic people and people with ADHD; people affected by PTSD or the effects of trauma; people living with anxiety, depression or burnout; with ME/CFS (chronic fatigue syndrome), long COVID or another illness that limits energy or thinking; with an eating disorder; and everyone who knows admin anxiety, the dread that a letter, a form or a call from an office can bring: ADHD makes admin harder to start and to keep track of, PTSD can turn an office's demands into a reminder of harm, and the two often come together. Its design is trauma-informed: safety, predictability and choice come first, nothing surprises or blames you, and what you do can be undone wherever the service it reaches allows it. Its design decisions are grounded in published research: for each one, the notes say what the studies found, how strong their evidence is, and what that evidence led Sioul to build or to refuse ([what the research says](../dev/research.md)).

## You decide what gets through

The world does not get direct access to your attention. Mail, calls, messages from other apps, the websites you keep, reminders and doses all pass through the same rules, and you set them. Each kind of time in your day has rules of its own: work, your admin, leisure, meals, sleep, and the free time or the pause you take at the press of a button.

Some things come at once: the code you just asked a website for, a dose, a call from someone you chose. Some wait for their time: a client's mail waits for your working hours, the tax office's for your admin hours, and nobody's work reaches your evening. Mail keeps every address in one list, each address in view in the hours it is for. Some are shown where you look, on the Porch or on your phone's home screen, without a notification. Some never reach you, such as the senders you blocked.

**Being shown is not being interrupted.** What waits on the Porch asks nothing of you until you look; only what you allowed may interrupt you.

Most software lets each app decide when it may interrupt you. Sioul turns that around: you set the rules once, and they hold for your mail, calls, messages, sites and reminders. [What reaches you, and when](notifications.md)

<figure markdown="span">
  [![Sioul's window. On the left, the places, one icon each. On the right, the Porch, open until 17:00: a confirmation link and a one-time code with its Copy button, then the mail of a project, from yourself and from people you know.](../assets/screens/porch.png){ loading=lazy }](../assets/screens/porch.png "Open the picture at full size")
  <figcaption>The Porch: what came in waits for the hours you chose; the codes you just asked for come at once.</figcaption>
</figure>

### Your devices follow your boundaries

Your attention does not belong to each device separately. Your computer and your phone are two ways into the same rules: what you set on one travels to the others, sealed, through a folder your own sync app carries. When your working hours end, work waits on all of them.

Do-not-disturb is one switch for every device: turned on at your computer, it holds on your phone, usually within minutes, and the other way round. A pause and Free time travel the same way. Each device then silences its own system, as far as that system lets an application do it.

Calls follow the same rules. On an Android phone, Sioul screens them: a call from someone who may not reach you now is declined plainly and goes to your voicemail, and the Porch tells you later who called. A call you missed from someone you know can become a task, "Call back", which closes itself once you have spoken. Sioul never answers a call and never listens. When you expect a call from a number you may not know, a click on any of your devices, your computer included, lets such numbers ring for an hour. [Do not disturb on every device](notifications.md#do-not-disturb-on-every-device) · [Calls](calls.md)

### A filter that learns what can wait

Most spam filters keep an inbox tidy. Sioul's protects your attention: it decides what can wait. It learns from your own mail, on each of your devices, your phone too: from your junk folders, and from every message you mark as spam or not spam, on any of them. Sioul sends your mail to no filtering service.

It judges strangers' mail only, never that of someone you know, a code you asked for or a project's mail. It does not pretend to be sure either: what looks like spam, or might be, waits in a folded queue on the Porch, without a count or a notification, until you have time to look. You choose what it does with each verdict; until you do, it moves nothing. [Spam, and your own filter](porch.md#spam-and-your-own-filter)

### Your letters back in your mail, sealed {#your-letters-back-in-your-mail}

Ordinary mail is not reliably encrypted end to end: servers encrypt it between them only when both agree, and it waits, readable, in every mailbox it reaches. So banks, insurers and public offices each built a "secure mailbox" behind its own login and code. Your own mailbox gets, at most, a note that something is waiting, and each office is one more place to remember, one more password, one more code: work that weighs most when memory, planning or energy are short, as they can be with ADHD, depression, burnout or PTSD. Nor did these portals keep the stores behind them safe: since 2020, breaches at France Travail, at two third-party payers of health insurance and at France Titres exposed the data of tens of millions of people.

Sioul does not encrypt mail for its own sake. OpenPGP, a key that stays on your security key (on a computer, and on a phone or a tablet held against it or plugged in), a password manager and second factors are there so that letters can come back to mail, sealed for you alone: no office then needs one store of everyone's messages, and on your side everything is in one window. That depends on the office: Sioul can receive and send encrypted mail, but cannot make an office write it. Until offices do, Sioul gathers their portals in one place too. [Why, with the sources](privacy-security.md#why-sioul-encrypts-mail)

## Day to day

### Your needs first, then the work

You set your meals, your rest and your sleep first. They are kept free in the plan, and so is the time to get ready, get there and come back around each event. Each day, you can say how it is: clear, haze or fog; a hazy or foggy day holds less. At its end, you can say whether it was too much, about right or too empty, and from that the plan learns how much a day holds for you; it never guesses your state from what you do. The work goes in the hours you have given it, as one next step, with the reason it comes now. Nothing is ever overdue: a date in the plan is not a debt.

### Leave it open, all day

Sioul is made to stay open around the clock, on the computer and in the background on a phone or a tablet, and to go unnoticed there, on the battery too. It works only when something changed. The Porch isn't made again when no mail came, and a calendar or a shared file is read again only once it has changed. A window put away draws nothing. The phone gathers its network work into one short step, and spaces its looks out while nothing happens. Work that can wait, such as training the spam filter, waits until the device is charging and idle.

On 11 November 2026, on a laptop in daily use (several mail addresses, calendars, sites kept open, sharing with a phone), Sioul's window at rest took 1.1 % of one processor core, against 3 % with the version of 8 November. Its phone, in step with that computer every two minutes, took 0.8 % of one core. Before this work, on 7 and 8 November, Android counted 0.7 % of the battery for Sioul over 16 hours off the charger, and the laptop's window averaged 3.7 % of one core over 17 hours, between Signal and Chromium, with 651 MB of memory where each of the others took 1.4 to 5.2 GB. [The measures, and what they leave out](install.md#resources-needed).

### A porch between the world and your attention

Nothing new walks straight in: arriving is not entering. Mail, the news from the "secure mailboxes" of banks and offices, chats, your phone's calls and texts, paper letters read from their scans, a payment your account may not hold, two events that need you at once: each waits on the Porch, sorted, for its time. The question is not what has arrived, but what belongs in your attention now. Each message is checked first, genuine or forged. The codes you just asked a website for come at once.

### Nothing to be afraid of getting wrong

No unread counts, no badges, no red, no streaks; new mail makes no sound, except, on a phone, the mail of someone on your Always through list during do-not-disturb, a pause or Free time; and nothing moves under your eyes. What you move, delete or send yourself can be undone for ten seconds, and Sioul says which acts cannot be taken back ([what a rule may do](rules.md#what-is-protected)). Forged mail is set aside, with the reason. Nothing is ever paid for you, and nothing is sent or deleted but what you asked for or set up, by an AI agent included. The words get the same care: a reminder says what it is, without calling you ill or praising you; stopping early is said as the ordinary thing it is; no forced cheer, no talking down.

## The software keeps the links

Most software splits one matter across a mail program, a calendar, a task list, a folder and a bank's website, and leaves you to remember how the pieces relate. Yet you never think "now I use my mail program"; you think "now I deal with this client". Sioul is built the second way.

**One appointment, the whole undertaking.** You scan a letter from the hospital. Sioul reads it on your computer and finds the appointment: one click puts it in your agenda, another adds the task that prepares it, where you write its steps (find the papers, write the questions) and what to bring. The bus there and back belong to the appointment, so Sioul knows when you must leave and when you are home again: it keeps that time free, lays the steps before you leave, and moves the buses when the appointment moves. The appointment opens its letter, its steps and its rides, and each of them opens it. The bill that follows, read from its own letter, is matched with the payment on your account.

Money works the same way: the Budgets page counts each account from one income to the next, and each payment keeps the mail, the invoice or the letter that told of it beside your bank's line. A matter you follow for months, a tax return, a lease, a client's work, can be a project: its mail comes to it by itself, and it lays its tasks, events, notes and people on one line of time.

## Your admin stays usable without Sioul

Interoperability is the ground of Sioul. Your mail stays on your mail server, your agenda and your contacts on your calendar and contacts server, your notes in a folder of Markdown files, your papers and letters as the PDF files and images they are: every program that speaks these standards opens them, with Sioul or without it. What Sioul adds, its own lines inside those files and its own records beside them, is plain text you can read and take out, though other programs do not act on it. Sioul gathers only the management of your admin and the links between things, in one application on each system you use, with fewer parts on a phone ([Platform limits](compatibility.md#platform-limits)). Its extensions turn closed services, such as a school's timetable or a salon's bookings, into ordinary calendars and address books, which you can share with people who do not use Sioul. What opens each kind of data, and the few places where this does not hold yet: [Your admin stays usable without Sioul](without-sioul.md)

## Your people

Admin is done for others too: a child, a parent you help, a partner. Sioul is made for people who carry it for others, or alone, or both: parents alone with their children, people who are autistic, have ADHD or both, the self-employed.

- **A page for each of your people**, in Contacts: their papers and where each stands, their agendas, their letters, the budgets and sites you keep for them. A child's identity card, the dentist, the school's letter and the pocket money, in one place.
- **The other parent's part, without a score**: each of a child's events says who takes it; **Who does what** never counts who did more.
- **The hand-over**: at 16 and at 18, one line says what passes to the child, with what Sioul keeps about them ready to give them.
- **Work money kept apart**: work budgets show in your working hours, and a share of each payment can be set aside for the declaration.
- **The whole outing counted**: the time to get ready, to get there and to come back.

Each of your people stays on your own devices, never written into a contact card, closed to AI agents until you open them; and Sioul watches nobody. [Sioul for parents](for-parents.md) · [Why it works this way](contacts.md#why-it-works-this-way) · [What the research says](../dev/research.md#who-the-findings-are-about)

## Working for yourself

Freelancers, consultants, the self-employed: the work you sell and the admin it brings live in the same window, from the client's first mail to the paid invoice.

- **A project per client**, whose mail comes to it by itself: by the client's domain or addresses, by words in a subject or in an attachment's name.
- **Time counted while you work**, by the focus timer, or for a meeting or a call in a few keys: `1h30`. The same record teaches the plan [how long things take](time.md#how-long-things-take).
- **What is left to bill**, for each project, in hours and in money, always in view.
- **The invoice made from your time**: a draft with a line per task at the project's rate, any other line beside them, and what your country's law asks said before you issue it; numbers that never skip or repeat, the mentions that law asks for (in France, « EI » after your name), a PDF/A-3 carrying its Factur-X electronic invoice, kept as it was issued and mailed from Sioul; then the money expected in your budget until it is paid.
- **A spreadsheet for your accountant**, and the same time and invoices on your desktop and your laptop, sealed end to end.

No time tracker, timesheet or invoicing service beside it, and no subscription: your clients and your invoices stay in your own files. [Sioul for consultants and freelancers](clients.md)

<figure markdown="span">
  [![The Projects page: Search and Filters above three projects on the left, each with its ⋮: Fernhill Library — website, chosen ("Fernhill Library · 5 tasks open · …"), Income tax 2026 ("Waiting · 3 tasks open") and Winter concert ("one task open"). The first is open on the right, with Edit and ⋮: under its title, "For a client · Fernhill Library · €55.00 an hour"; Where things stand, its Next step "Sketch two layouts for the homepage", Waiting for "Invoice Fernhill for the mock-up stage · Waits for “Send the mock-up to Iris”.", Next date "Invoice Fernhill for the mock-up stage · Date asked", with its day; "Its other notes and files (2)", folded; Board, List, Gantt, Note time and Make the invoice; "5 tasks open, 2 done", then the time noted and the time to bill, with its amount; the link Kept from AI agents; "Client profile: A business · France · 904 123 452 · accounts@fernhill.example.com", with Client profile…; "Mail that comes here by itself", folded; Invoices, No. 2026-001 with its day and €990, Paid ticked, with Print again; On one line of time, Coming: "Invoice Fernhill for the mock-up stage" and its day; at the foot, Add, Link to…, Ties with 24, and Delete greyed.](../assets/screens/projects.png){ loading=lazy }](../assets/screens/projects.png "Open the picture at full size")
  <figcaption>A client's project: its tasks, its time, its mail and its invoices, on one line of time.</figcaption>
</figure>

## When capacity changes

Sioul was designed first for the people named at the top of this page; the same needs come with irregular eating, with caring for someone, with a bad stretch of life.

Admin anxiety is not laziness: putting off a letter protects your mood for now (Sirois & Pychyl 2013). And administrative burden weighs most on the people with the fewest resources left, executive function and health among them (Christensen et al. 2020): people reporting ADHD, anxiety or chronic pain find tax and student-aid rules more burdensome, and those with ADHD or pain lose the aid more often (Bell et al. 2023). Sioul works from what a day can hold, which changes, not from a diagnosis: it needs none, and guesses nothing about your state. You say what you can do, and it plans around that.

People with a disability or a long-term health condition work for themselves more often than others (U.S. Bureau of Labor Statistics 2026), and studies link ADHD to self-employment (Verheul et al. 2016); some say they left jobs that would not adapt to them (Adams et al. 2019). Working for yourself brings the admin an employer would otherwise do, of exactly the hard kind: quotes and invoices, taxes, contributions, clients, the bank. So Sioul carries a small business too ([above](#working-for-yourself)).

## In the window

<div class="grid cards" markdown>

-   :lucide-inbox:{ .lg .middle } __The Porch__

    ---

    New mail from every address, checked and sorted into lanes; calls, texts, letters, money and the sites you keep, each in its section; the codes you asked for, at once.

    [The Porch](porch.md)

-   :lucide-list-checks:{ .lg .middle } __One next step__

    ---

    The one step to take now, and why; the day laid out around your meals and appointments. Starting is helped, and stopping counts.

    [Tasks](tasks.md)

-   :lucide-sunrise:{ .lg .middle } __Hours set in advance__

    ---

    Work, your own admin, leisure, meals and sleep, Free time and Too much. Each address, site, budget and task belongs to one or several; the rest waits, out of sight. While you sleep, only what you let through disturbs, such as your doses.

    [Hours](hours.md)

-   :lucide-heart-pulse:{ .lg .middle } __Meals, rest, medicines__

    ---

    Meals, naps and the night kept free in your plan, and moved for one day in a tap. Each dose reminded once; when Sioul cannot know whether it was taken, it says so. Nothing about food: no portions, no numbers, no "missed".

    [Health](health.md)

-   :lucide-folder-open:{ .lg .middle } __Everything tied together__

    ---

    Mail from every address in one list, your phone's texts and calls, agenda, contacts and your people, notes, projects, time and invoices, budgets and bank accounts, papers, paper letters read and filed, medicines, and the websites you have to check.

    [The window](first-steps.md#the-window)

-   :lucide-house:{ .lg .middle } __Yours__

    ---

    Plain files and your own accounts. What your devices share goes sealed end to end, through a folder your own sync app carries. No server of ours.

    [Sharing between your devices](sharing.md)

</div>

<div class="grid" markdown>

<figure markdown="span">
  [![The Tasks page on "Now": one step, the reasons it comes now and about how long it takes, with buttons to start it, mark it done, put it off, see its details or say what makes it hard.](../assets/screens/tasks-now.png){ loading=lazy }](../assets/screens/tasks-now.png "Open the picture at full size")
  <figcaption>Tasks: one next step, and why.</figcaption>
</figure>

<figure markdown="span">
  [![The Sites page: the sites for these hours listed on the left (a chat, with a dot for its news, and video calls), then those of other hours (a bank, the tax office, a health insurer), shown muted, and Pin a site and Usual sites below.](../assets/screens/sites.png){ loading=lazy }](../assets/screens/sites.png "Open the picture at full size")
  <figcaption>Sites: secure mailboxes and chats, logged in once.</figcaption>
</figure>

<figure markdown="span">
  [![The Budgets page on its Overview: each account in sentences until its next income (whether it holds every payment, what is left for everyday spending, what would be missing without it), the balance ahead as a step line, then each budget in words: what is paid, what is still to come, what came in, and how it should end.](../assets/screens/budgets.png){ loading=lazy }](../assets/screens/budgets.png "Open the picture at full size")
  <figcaption>Budgets: each account until its next income, said in words.</figcaption>
</figure>

<figure markdown="span">
  [![The Hours tab of the Settings page: the time zone, then working hours and hours for your admin, each day of the week ticked or not, from a start to an end.](../assets/screens/settings-hours.png){ loading=lazy }](../assets/screens/settings-hours.png "Open the picture at full size")
  <figcaption>Hours: work, your admin.</figcaption>
</figure>

</div>

## An act of care

Sioul is the working counterpart of a book by the same author, *Design and Engineering, in Spite of Open-Source* ([free, in PDF and EPUB](https://editions.aurelienpierre.com/en/concevoir/)). Its conclusion uses "a word engineering never utters: to design is to care". It also describes what happens to the people least equipped for it: "First, everyone is conscripted to the computer, for tasks that got done fine without it; then the least equipped are technically set up to fail; then they are made to carry the blame." Everyday admin is where this happens most, and where Sioul applies the book's method. One test decides everything added to it: does it take work off the person, rather than move it somewhere else?

The same reasoning decides [how Sioul is built](how-it-is-built.md). Your data stays on your devices, in plain files and open formats, and in your own accounts. Your notes are a folder of Markdown files that Obsidian and Nextcloud Notes read as their own ([Notes](notes.md#the-same-folder-as-obsidian-and-nextcloud-notes)). What travels between your devices goes sealed, through a folder your own sync app carries. There is no server of ours, and nothing reaches the developer. The code is free software, under the GPL. A tool meant to lift the weight of administrative machinery cannot, without contradicting itself, tie you to a service you cannot leave: as the book puts it, "a tool serves its user, or it betrays them".
