---
description: Tasks in Sioul - one next step with its reason, tasks that wait for each other, the day laid out around your events, meals and rest, nothing overdue, focus without pressure, and closing the day.
---

# Tasks

## In short {#in-short}

A plan written as a list is a wall: every line is there at once, and the next step has to be found again each time. Sioul turns the plan into tasks that wait for each other, and shows the one step to take now, with the reason. It lays out your day by itself, around your events, your meals and your rest, in the hours you keep for each kind of work, and nothing is ever overdue. You say how the day is, clear, haze or fog, and a hard day holds less. Your tasks are standard tasks on your own calendar server, which your phone and your other programs see.

<figure markdown="span">
  [![The Tasks page on "Now". At the top, the tabs Now, The day, Routines, List, Board and Gantt, the Tasks settings at their right; then "How is today?" with Clear (chosen), Haze and Fog. In the middle, when the steps that need an open office come back, and how much time the steps take until the next date, out of how much room, then one card, "The next step": "Sketch two layouts for the homepage", "Part of: Fernhill: homepage mock-up · Fernhill Library — website", why it comes now ("Second step of “Fernhill: homepage mock-up”.", "You started it.", that Send the mock-up to Iris waits for it and belongs to a task with a date, "It frees two other steps."), "About 4 h" and where you stopped, with Start, Done, Put off…, Details and What makes it hard?. Below, "After that": "Send the mock-up to Iris", "About 30 minutes · Waits for: Sketch two layouts for the homepage"; then "Other choices" and "Done this week", folded; at the bottom, Work done and the link The whole day.](../assets/screens/tasks-now.png){ loading=lazy }](../assets/screens/tasks-now.png "Open the picture at full size")
  <figcaption>Now: one step, why it comes now, and the one after it.</figcaption>
</figure>

## Protected by default {#what-is-protected}

- Your tasks go only to the calendar server you chose, always over an encrypted connection: Sioul refuses a server address that is not encrypted.
- Your password stays in your system's keyring, never in a file Sioul writes. With Google, you sign in on Google's own page; Sioul never sees your Google password.
- How each day went, the time you spent and where you stopped stay in plain files on your devices. Between your devices they travel sealed, through a folder your own sync carries: the folder and its server see that something changed, never what ([Sharing](sharing.md)).
- A list can live in Sioul, on no server: it then reaches your other devices only through that sealed sharing. Or on this device only: it then reaches none of them.
- What you rate on a task (what it costs, what it gives back, how it was) is part of the task, so it is stored on your calendar server like the rest of the task. Choose a server you trust with it, or a list kept on this device.
- GitHub, through its extension (Settings ▸ Extensions), is only read, with a token of yours kept in your keyring: nothing is written to GitHub.
- There is no server of Sioul's. Nothing about your tasks or your days goes anywhere you did not set up.

## Now {#now}

**Now** shows one step, why it comes now, and the one after it:

- "Its date is 30 October: three weeks left."
- "It frees two other steps."
- "Nothing comes before it."

A step of a bigger task says which, and, when that task prepares an appointment, what it comes before: "Second step of “Going to the doctor”. It comes before Bus 24 at 13:10." Then its next step comes after it. Nothing counts what is left.

When several steps are equal, Sioul picks one and says so; it does not hand you a choice to make. Two other choices wait behind **Other choices**. Folded below: what is started, what you might do **if you want**, and what got done this week.

Five buttons: **Start**, **Done**, **Put off…** (the same four lines as on a task's card: **Not now**, **Not today**, **Do at…** and **Give up**; see [A task, open](#a-task-open)), **Details** (the task's details, nothing started) and **What makes it hard?**

Finishing says what it changed, once, in the status line: "Done. This frees: Send the registered letter."

## A new task {#a-new-task}

**New ▾ ▸ A task** opens a new task on the right (on a small screen, it takes the page), from anywhere: one line to type, and nothing else to fill. On a phone, **+** at the end of the page's line opens the same menu. **Add ▾ ▸ A task** on a message, an event, a note, a contact or a project makes one with its title and its tie already given.

- **One line**: "Polish the shoes tomorrow ~20m". What the line says besides the title is read as you type it, as for [a step in one line](#making-a-task-in-one-line): a day to start, `~` how long, `#` a project or a category (added to those it has), `{…}` the date asked. Each thing understood shows as a pill with ✕: a tap on it puts its words back into the title, for good. A number stays in the title ("chapter 2.3", "order #12345"), and so does a title Sioul gives (a message's subject): only what you type after it is read. Words you delete take what they set with them, unless you changed it by hand. Enter makes the task.
- **Its pills under the line**, already set: its **list** (hidden when you have one list only), what it is **for** (work, your admin, leisure: see [Hours](hours.md)), its **category**, faint while it has none; then how long it takes, its date or how it comes back, and **+ Detail**. Each pill is changed where it is, with a tap, before the task is made. The list decides who can see the task, since a list can be shared with colleagues or family. What it is for is set in advance: your hours choose, within what the list is for, and its menu says so. A list for work and your admin, in your working hours, gives work; a personal list in the evening gives leisure. Choosing another list sets it again, until you choose yourself. A task made from a project, or with tags, that already say what it is for is not set over them: it follows them. With no list and no hours yet, nothing is set.
- **+ Detail** holds every other field, each a line: its steps, its notes, a project, someone it is done with, what it waits for, the time to get there and get ready, what it costs and what it gives back, an open office and billing, its kind, **Busy while I work on it**, the supplies it uses. A line chosen shows its field on the card, and only then.
- In the Tasks ⚙, **New tasks go into** sets the list a new task starts on (new tasks from AI agents go there too), and **What a new task is for** chooses between *As the hours say, within its list* and *As its list says*, the list's whole domain whatever the hour.
- The task is made when you press Enter, or when you leave its card with something typed; never by a tap on a pill, so its list can be chosen until then. Sioul going to the background on a phone keeps the line as it is. From then on, each change is kept as you make it, as for any task.
- Closing it keeps what you typed: with a line, the task is made; without one, nothing is. A task made by mistake is deleted like any other, with **Undo**.

**New task list…**, in Tasks ⚙ (**Lists ▸ Manage…** opens it), makes a list for tasks where you choose: on one of your servers, in Sioul on no server, or on this device only. It is the form that makes an agenda in Agenda ⚙ ▸ **Your agendas**, for tasks alone: its place, its name, its colour, whose it is and what it is for. Sioul never makes a list on this device by itself. With no list yet, the page shows the same form in its place.

A list made or removed on its server, or in another app, appears or goes while Sioul runs, without restarting it: at each sync, and as soon as you open Tasks or the Agenda (at most once every five minutes).

## Saving a change {#saving-a-change}

The circle before a task marks it done: its tip and screen readers say **Mark as done**, and a faint ✓ shows in it as you point at it. The window never waits for the write. The row shows the task done at once, and says **Saving…** until it is written here, then sent to its server. A second click meanwhile sends nothing, so two opposite orders never reach the server. Once written, the row keeps it until the views have read it, so nothing flickers back. When a change cannot be written, the row and the task's card say why, calmly, with **Try again** and **Leave it**; the task's later changes wait behind it, so nothing is written over it. A new task whose list is gone meanwhile (removed on its server or in another app) is never put in another list: **Back to the form** gives its form again to choose one. A change still waiting when Sioul closes is written at the next start. The same holds for every field of a task's form, the date asked among them: each change is written in its turn, apart from the window, and a date asked that would come before the start is said at once, nothing written.

## A step in one line {#making-a-task-in-one-line}

In a task's form, the line under its steps ("A step, in one line") takes a step in one sentence; it goes into the task's own list, with its project:

```
Call the tax office tomorrow ~15m {30/10}
```

At the end of the line, in English or French:

| Write | For |
|---|---|
| tomorrow, friday, next week, in 3 days, 30/10, 30 October (or *demain*, *vendredi*, *dans 3 jours*…) | the day it can start |
| `~15m` | how long it takes |
| `#taxes` | a project or a tag |
| `{30/10}` | the date asked, from outside: a deadline |
| every 14 days, every 2 weeks, every month (or *tous les 14 jours*, *toutes les 2 semaines*…) | it comes back that long after the last time it was done |
| every tuesday, the 5th of the month (or *chaque mardi*, *le 5 du mois*) | it comes back on those dates, from the next one |
| `@call`, `@write`, `@online`, `@out`, `@read`, `@think`, `@make` | its kind |

What Sioul understood shows as small labels before you press Enter. A first word that says it plainly also gives the kind: "Call…" is a call. "Ask…" says nothing, since it could be a call or a message.

## Nothing is overdue {#nothing-is-overdue}

- A day to start that has passed says nothing: the task is simply free.
- A date asked from outside is said as time left: "By 30 October: three weeks left". Once passed, "Date asked: 1 October". Never in red, never counted.
- The plan always starts from today. A new day starts clean.

**Not now** and **Not today** are honoured without argument. **Not now** means "not yet": while an appointment or a meal holds you, the step waits for its end ("Put back until after Oven, 09:15."); otherwise the day's other steps come first, and it comes back before anything of another day. **After…** in the same menu lets you choose the moment: the end of something still to come today, or an hour. Meanwhile it stays in sight under **Later today** on Now, with **Resume now** in its menu, and on the day's page; **Undo** on the status line takes it back. It keeps its day, never past its date asked. On a task with steps, both act on its open steps. **Not today** puts it off until tomorrow, with the steps tied to it (those that wait for it, or that are part of the same task), so that the next step comes from something else. On a task that comes back every day, **Not today** skips this turn instead: the next one is tomorrow anyway ([A task that comes back](#a-task-that-comes-back)). A task that is [not negotiable](#not-negotiable) has no **Not today**.

Nothing counts what you did not do: no streak, no score, no count of postponements. **Done this week**, folded under Now, shows what got done, a turn of a task that comes back included.

## How is today? {#how-is-today}

At the top of the page: **Clear**, **Haze** or **Fog**. Only you know; nothing is guessed from what you do.

- **Haze** keeps less for today.
- **Fog** shows only small steps. One step is a full day.

Haze and fog lower what today holds as well as its room ([What a day holds](#what-a-day-holds)). Saying how today is can only make the day lighter, never fuller.

An AI agent you connect says how today is only when you ask it (`day_weather`), and reads it with **Now**.

A task can also say **what it takes**, in its panel: *light*, *the usual*, *heavy*, or *it gives back* (a walk, music). A clear day takes two heavy tasks, a hazy day one, a foggy day none. What gives back takes no room in the plan and is never pushed: after a heavy step, it is offered. Once one of its costs is rated ([below](#what-it-costs-and-what-it-gives-back)), the word follows the ratings instead of being chosen.

## Starting, and stopping {#starting-and-stopping}

Starting is the hard part, so it is helped. **Start** offers **Just two minutes** first, then 15, 25 or 45 minutes, or **Without an end**. It is on Now, on a task's card, and in a task's menu (a right click or a long press) in **List**, **Board** and **Gantt**, for any task, at any hour. A task with steps is started on its steps, one at a time, from each step's row on its card: a small clock starts its timer and stops it, its minutes beside it. Starting one stops the other.

The focus window stays on top while you work elsewhere (on a phone, it floats over the page at its bottom right corner, and steps aside while you write a message). It shows the moment you choose how long; if the timer cannot start, the task's card says why. A disc drains, in a neutral colour, without ticking and without sound. On Linux and on Android, a notification also shows the time running, with **Pause**, **Stop** and **Stop and done** ([Time](time.md#where-time-comes-from)). Time spent away from the timer: **Start ▾ ▸ Note time…**, from when to when, on that task. Started, a task still to do goes among those started, by a preset of the rules, **A task started with its timer** ([Rules](rules.md#presets)), quietly, its **Undo** in the rule's card.

On a task's card, **Start** itself shows its timer while it runs: *Running · 12 min*, or *Paused · 12 min* (the time alone where a phone's width is short), and follows at once a press on the notification or on another device. Pressed then, it stops the timer, as the notification's **Stop** does, said on the status line with **Undo**; then one line, **What was done this time…**, waits at the top of the card if you want to say it: Enter keeps it beside that round, under **What was done**, and nothing typed keeps nothing. While another task's timer runs, **Start** stays as it is, and starts this one.

- While it runs: **Pause** (**Go on** once paused), **Five more minutes** when the session has an end, and **Stop**.
- Sioul updated, or the device restarted, while it runs: the timer goes on, its time counted, and on a phone its notification comes back without opening Sioul.
- Two minutes before the end: "Two minutes left: time to find a stopping point."
- At the end: **Keep going**, or **Stop here, it counts**.
- Stopping offers two lines, each optional: **What was done this time…**, kept beside that round on the task's card (**What was done**), and **Next time, start by…**, shown when the task comes back.
- **Busy while I work on it**, on the task's panel: while its timer runs you are busy, and with **While busy** ticked do-not-disturb holds on every device; its time counts in the availability you share ([Busy](notifications.md#busy)). Off unless you turn it on. On a task with steps, a step's timer makes you busy too. Under the switch, a line says what the availability you share holds for the task, or that its time is not known yet.

The time is noted for the task, and for its project: to bill it, and to learn how long things really take ([Time](time.md)). The time spent on a task's steps counts for the task too: once it is done, all of it is set against the task's own first guess ([How the plan learns](time.md#how-the-plan-learns-from-your-time)). A timer you forgot is cut when you stop it, and the stretch says so ([Time](time.md#where-time-comes-from)). Every 45 minutes, unless you change it in [Health](health.md#moving), a pause to move is offered: **Pause now**, with a line on where you stopped, or **Not now**; missed, the session keeps counting.

**Where you stopped.** Whenever something interrupts you (a pause, a meal, the night, the end of the day, a timer stopped), you can leave one line on where you were; **Where I stopped…**, in the card that opens from now's words at the start of the bar, leaves one at any time. It shows again at the top of the Porch and of the Tasks page, and in the focus window, until you press **Done**. When you [share between your devices](sharing.md), your other devices show it too.

### In the background {#in-the-background}

Some tasks go on without your hands and stay on your mind: a program that builds, a washing machine, an oven, an answer you wait for. Put such a task **In the background**, and take another one in hand meanwhile.

- **In the background** sits beside **Pause** and **Stop**, on the timer only: the focus window and, on Linux and Android, the notification. No task card gains a button.
- It asks when you want to come back: **Back in 15 min**, **Back in 30 min**, a time you type (10:45), or **When I want**. One line, if you like, says where you stopped.
- The task in hand stops there, and its minutes are kept, as **Stop** keeps them.
- Under the task in hand, the timer shows one line per task in the background: "In the background: the build, back in 11 min". Touch a line to take its task back in hand. On a phone, the same notification carries the lines, never a second one; with nothing in hand, its buttons are **Go back to it** and, when you chose a time to come back, **10 more minutes**.
- On the task's card, **Start** then reads "Waiting · 14:10"; press it to go back to the task, early or not.
- At the time you chose, Sioul says it once: "The build: 15 min have passed.", with **Go back to it** and **10 more minutes**. Do-not-disturb and the pauses still decide when it may ring: then it waits, and is said once they end. With **When I want**, nothing is said.
- An AI agent, or a program through the command line, may say that a task you put in the background needs you: "Sioul needs you: 2 decisions to take". The words show on its line, as plain text on one line, and are said once. Only a task you put in the background can ask for you.
- **A short wait goes there by itself**: a step is done and the next one waits less than three hours for it (a dough that rises, a machine that runs). The timer then shows the next step and the minutes left. When the wait ends, its reminder says so, once. The rule **A short wait goes in the background** does it: turn it off in the Rules table.
- Started a second task without pressing **In the background**? The first one stops, as before, and the timer offers **Keep it in the background** for a few minutes. Sioul does not guess that you are coming back.
- **What to do meanwhile?**, under the lines, shows up to three tasks only when you touch it: free now, short enough to be done whole in the time left, and light for the mind (thinking 3 or less, or marked light). A task that says neither its length nor its weight is never offered.
- A task done or given up while in the background leaves it by itself.

The minutes belong to the task in hand. The time in the background is kept apart, never billed and never added to the task's own minutes: the Time page and agents read it beside the rest ([Time](time.md#where-time-comes-from)). In the day's load, a task in the background keeps its cost for thinking, feelings and worry, since it is still on your mind; its cost for the body stops ([What a day holds](#what-a-day-holds)). Busy, the pauses to move and do-not-disturb while you focus follow the task in hand alone.

The call back is a rule of Sioul's own, **A task in the background calls you back**, in the Rules table: turn it off there, or make your own rules on what a task in the background does ([Rules](rules.md)).

Your other devices see the same tasks in the background once each of them runs a Sioul that knows them; until then each device keeps its own.

### What makes it hard? {#what-makes-it-hard}

Six answers: *I do not know how to start*, *It is too big*, *I dread it*, *It is boring*, *No energy today*, *I need someone*. Each brings one help: the task's details opened, with its notes and messages; a step added; two minutes offered (**Just two minutes**, under the card: the time starts only when you press it); a lighter day; or a page for whoever helps you ([Handing a project over](projects.md#handing-a-project-over)). Only **Start** starts the time.

## The day {#the-day}

**The day** is a page you write on. At the top, one list by time: the day's appointments, and its tasks at the hour the day gives them, then the tasks the hours cannot hold, marked "–". A task's circle is its tick: press it to mark the task done without opening it; press the row to open its card, or press and hold (a right click) for **Done**, **Earlier**, **Later**, **Not now** and **Not today**. A task asked for today shows its diamond and "before 19:00", with its minutes; one you put back says "later today". A line you write that starts with an hour, "15:00 call the bank", sits among them at that hour, kept as you wrote it. On a day with a task asked for an hour today, a line at the top says whether it fits: "By 18:15: about 1 h 35 of steps, 2 h 40 of room." Today opens at the present hour; what is over is above. Below, what you write: short lines, kept exactly as typed. Nothing invites you to write, asks a question or counts anything. **Now** links to it ("The whole day"). On a wide window the clock shows the hours beside the page.

**From before**: what was asked for an earlier day and is still open stays on today's page, after the day's list, with the date it was asked for, until you do it, move it or say **Not today**. **Date passed**, at the top, hides these tasks or keeps them alone.

- **Write a line**: type in the field at the bottom and press Enter. A line stays a line. Once words are typed, two buttons say beforehand what they would make of them, "Task Thursday", "Appointment Thursday, 14:00", and make it when you press one; the line on the page is then tied to it. Tasks ⚙ **Enter on the day's page** can make Enter write a task instead.
- **A line pressed** opens its menu: make it a task or an appointment, strike it out, change it, take it out. A line tied to a task or an appointment opens its card; its circle fills once the task is done. Each change has its **Undo**.
- **Earlier days** come above, by scrolling up. Only the days you wrote on are there: a day with nothing written has no page and shows nothing. Pressing a line of an earlier day also offers **Take it up today**, which writes it again on today's page and leaves the old one.
- **Another day**: ◂ and ▸ beside the date, or ⋮ **Go to a day…**; **Today** brings you back. The field then says which day it writes for.
- **From anywhere**: **New ▸ A note ▸ A line on the day** opens today's page, its field ready.
- **At midnight nothing moves.** A line stays on its day. A task comes back by the plan, on the day it chooses. Nothing marks what was not done.

Each written day is one Markdown file in your notes folder, `2026-12-23.md`, the name other notes programs give a daily note. The first line you write asks once where to keep them, proposing « Journées », or the folder your daily notes already use. The file holds only what you wrote; the appointments and tasks are read afresh around it, never copied. Two devices that wrote on the same day apart keep every line: Sioul joins them at the next reading, and a copy left by a conflict goes only once everything it held is on the page.

### The day's order by hand {#order-by-hand}

Put today's tasks in the order you want: the day lays the same tasks in it, and their hours follow.

- **On the page**, drag a task by its grip, the three lines at the end of its row. Or open its menu (press and hold, or a right click) and choose **Earlier** or **Later**. With the keyboard, Alt+Up and Alt+Down on its row.
- **On the hours**, drag the step sooner or later, or choose **Earlier** or **Later** in its menu.
- **Your order comes first today**: before what is important, what can wait, what is started, and the order a steady plan keeps.
- **What does not move stays**: an appointment, a pinned task, opening hours, a wait, a step that comes before another. The task goes as near as it can, and the status line says its hour and why.
- **Your order holds over an hour asked too.** When a move makes another task of today miss its hour, or leaves it no room, the status line names it; **Undo** puts everything back. To keep a task's hour whatever the order, make it **Not negotiable**.
- **For today only**, on all your devices (a device with Sioul 0.7.1 keeps the plan's own order); each device's moves are kept when two of them change the order. **Undo** takes the last move back. **Plan again**, in the page's **⋮** or on **Now**, forgets the order, and so does the next day.
- To hold a task at an hour, choose **Do at…** ([Pinned to a time](#pinned-to-a-time)).

### The hours {#the-hours}

The clock at the top right shows the hours in place of the page, and back; Sioul keeps your choice on each device. The hours are the [Agenda](agenda.md#day-and-week)'s Day: everything with a time shows, and its cards, its drags and its "+" work as in the Agenda. They lay out the day: your hours by what they are for (work, your admin, leisure), the events at their times, your meals and naps ([Health](health.md#meals-rest-and-sleep)), and the steps the plan gives today in the hours meant for them, from now on, with a pause between them. A task due or starting today that the plan could not lay shows all the same, quietly, at its own hour or with the day. The hours show the steps of every area, whatever the hour; the button beside **Agendas** ("All areas ▾") keeps those of the areas you tick ([Which steps](agenda.md#day-and-week)). The time kept before and after a task or an event shows apart, "Around: …". A line shows where now is; the step under way is marked, the next one outlined. What you finished or dropped is not drawn, so that the day stays readable: **Done this week**, folded under Now, lists it, and Search finds it with **Done**.

The day follows the clock: the line moves with the minutes, and the day is laid out again from now every five minutes and whenever you come back to Sioul, with what your other devices marked or noted meanwhile, and at once after anything changes what it holds ([The plan](#the-plan)).

It is a layout to look at, never a schedule: nothing is written into the tasks; a time you pin a step to is an event in your calendar ([below](#pinned-to-a-time)). What does not fit before the day ends keeps its place in the plan, said in one line.

**Move a step by hand**: drag it sooner or later in the day. It changes the order of the day, and the hours follow; nothing is pinned ([The day's order by hand](#order-by-hand)). A step you pinned, its time in colour, goes to the time you drag it to; right click it (or hold it and let go) for **Let the plan place it**, which takes its block away. Nothing else of the task changes: its day to start and its date asked stay as you set them. You can also drag a meal or a nap (as on the [Health](health.md#the-day-and-the-week) page) and an event of a calendar you can write to (as in the [Agenda](agenda.md#moving-an-event-by-hand)). While you drag, the new times show, by five minutes; let go, and **Undo** waits ten seconds. With a mouse, press and drag; on a touch screen, hold until it lifts, then slide; a plain swipe scrolls.

The day spreads what it asks:

- never two heavy steps in a row;
- after a heavy step, a light one, or a quarter of an hour's break first;
- two steps that weigh on the same thing (thinking, feelings, anxiety, the body) are kept apart when another step can come between.

What you do elsewhere goes together by place: the steps of one shop follow each other, with the time to get there and back around them (twenty minutes each way, unless the task says its own), and never between two things that happen somewhere else. **Now** offers such a step when its time comes.

Say how you usually go, on foot, by bike or by car (the page's settings ⚙, **Getting around**), and Sioul works out about how long each way takes, from the places it already knows: a contact's address found on the map before, your own places, an event's. Then a shop on the way of an appointment goes just before or just after it, several stops make one trip by the shortest way, and **Now** says when to leave: “Leave around 17:35, about 40 min by bike.” An appointment with no journey keeps about the time to get there and back free. These times are rough: a journey you add, or the task's own time to get there, always wins. When you know better, right-click or long-press the band **On the way** in your agenda, or the errand, and say how long this way takes you: the plan uses it from then on, both ways, on all your devices. The journeys you add to your appointments count too: the middle one of the last five replaces the rough time. The rule **Remember how long my journeys take** does it; turn it off in [Rules](rules.md) and only the times you say are used. A place Sioul cannot locate keeps the twenty minutes. Nothing is sent anywhere.

By bike, the plan counts the wind of that hour, from the forecast your [weather](weather.md#the-wind) already shows: with the wind in your face a ride takes longer, and the plan says it: “On the way, about 65 min by bike (head wind, 15 min more).” With the wind at your back, only a ride home gets shorter: it never makes you leave later. A time you said yourself, a journey you added and a ride under ten minutes stay as they are. Without a forecast for that hour, or with one more than twelve hours old, nothing is counted.

An errand with no date waits up to a week for a day that passes near its place, and its card says so: “Thursday, on the way of Dentist.” When several shops would do, press **Another possible place…** under the task's place: Sioul takes the one on your way. **How you go** says that you take the car for this one task. In the same settings, **Trips in dry weather** and **Trips in daylight** keep errands on foot or by bike out of the rain and the dark; a date asked still wins.

The day keeps two slots of **Time for you**, half an hour each:

- one right after the day's heaviest step or appointment;
- one in the evening, once your hours are over.

They are yours to fill or to leave empty, and they are quiet: messages from sites and the pauses to move wait until they end. Doses, meals, codes you asked for, calls and an event's alarm still come. Once you have said some things gave back well ([How was it?](#how-was-it)), one of them may be suggested, a different one each day. **Time for you** can be turned off in the Tasks ⚙.

After the last step, some time is kept free, in case steps take longer ([How long things take](time.md#how-long-things-take)). Like the slots of time for you, it keeps its place in the day with no words written on it; rest the pointer on it to read them, and a screen reader says them. When something changed what today holds, a line above the day says why, in words.

<figure markdown="span">
  [![The day: the tabs Now, The day (chosen), Routines, List, Board and Gantt, the Tasks settings at their right; then ‹ and › around "Today" and its date, the clock and ⋮; then one list by time, each row's hour at the left and its length or end at the right: 09:00 Sam, until 12:00, an appointment marked by a bar; 09:05 "Thank Oskar for the photos", 15 min, its circle filled and its words struck through; 10:15 Fernhill: homepage review, until 11:15, another appointment; 14:05 Sketch two layouts for the homepage, 120 min; 16:45 Write a quote for the Greenfield Cooperative, 15 min; then, marked "–", Passport: book an appointment at the town hall, 15 min; at the bottom, the empty field "A line".](../assets/screens/tasks-day.png){ loading=lazy }](../assets/screens/tasks-day.png "Open the picture at full size")
  <figcaption>The day: one list by time, and the field to write a line.</figcaption>
</figure>

## List, Board, Gantt {#list-board-timeline}

One tab away from Now:

- **List**: every open task in the plan's order, grouped **By project** or **By list**; or one after the other **By date asked** (under **Date passed**, **Coming up**, then **No date**), **By creation** or **By change**, the newest first, with **Reverse order** for these three. The optional ones come last. A task with steps is one row: "Going to the doctor · Thu 29 Oct 14:00 · next: Brush teeth" (its appointment's time, when it prepares one, then its next step); its arrow ▸ shows its steps under it, in their order, and ▾ folds them again. Sioul remembers which you opened; a search shows every step.
- **Board**: *Free to start*, *Started*, *Waiting*, *Done* (the last two weeks). A task with steps is one card, where its step furthest on is, until its arrow shows its steps. Cards move by dragging, with a mouse or a touchpad; on a touch screen, a drag scrolls the board. On a phone, the columns stand one under the other. "Waiting" is decided by what each task waits for, and each card says what. Past three started tasks, one line asks: "Finish or park one?"
- **Gantt** (it was called Calendar): each open task on its days, the date asked as a small diamond, days without room shaded. A task with steps is one bar, over its steps' days, until its arrow shows them. One project, or all. A project's **Gantt** button opens this view, kept to the project.

<figure markdown="span">
  [![The List: the tabs Now, The day, Routines, List (chosen), Board and Gantt, with ⋮ and the Tasks settings; then Search, the filters "To do · Started", Area, Category, Project, Lists and More criteria…, and the order "By project" at the right. The tasks grouped by project, each with its circle to tick, its category's icon and a coloured dot at the right: Fernhill Library — website, its bigger task "Fernhill: homepage mock-up" folded on one row with › and "next: Sketch two layouts for the homepage" under it, then "Invoice Fernhill for the mock-up stage" (its date and the days left, "About 15 minutes · Waits for: Send the mock-up to Iris") and "Fernhill: opening hours page"; Income tax 2026, three tasks, "Read the 2026 tax notice" ("two weeks left · About 20 minutes") first; then Without a project, from "Book the climbing gym for Saturday" ("three days left · About 5 minutes") on.](../assets/screens/tasks-list.png){ loading=lazy }](../assets/screens/tasks-list.png "Open the picture at full size")
  <figcaption>The list, by project.</figcaption>
</figure>

On **List**, **Board** and **Gantt**, one line under the tabs searches and filters, the same choices for the three: **Search** (words of the title, the notes or the categories); the state (**To do** and **Started** unless you tick **Done** or **Given up**; the Board and the Gantt show only the states you tick once you change them); the domain; the category, several at once, or **No category**; the project, or **No project**; the lists; whom the tasks are given to (**Me** unless you choose, or **Nobody**, [Tasks given to others](#tasks-given-to-others)); then **More criteria…**: the type, with a date asked or not, the dates passed (shown, hidden or alone), between two days. Each says its value once you set it, and **Show all** puts everything back. Done and given up tasks are those of the last two weeks, and all of them once you search or give days. **Now** and **The day** follow none of it. The plan stays whole: a call that waits for a message still waits. Sioul keeps your choices on each device, but the words and the days. On a phone, they fold behind one button, **Filters**, which says how many are set: "Filters (2)".

The category's box offers only the categories of the tasks in view: those of the project chosen, on the lists ticked. A list someone shares with you, unticked, keeps its categories out of the box, so they do not mix with yours; ticked again, they come back. When a category you chose is on no task in view any more, it is taken off the filter and Sioul says so once. A task's card and the bar that changes several tasks still offer every category.

**Your hours shape Now alone.** The day, List, Board and Gantt show every task, work, admin and leisure, whatever the hour: a work task is there in the evening too, and The day shows today's steps of all of them. Now stays calm and shows what the hour is for.

**Lists**, among them, is the agenda's own filter, its task lists here ([Agenda](agenda.md#several-agendas)). On Now, a list it leaves out, a work list in the evening or one you unticked, keeps its tasks out, the plan whole. On List, Board and Gantt, only what you said leaves a list out, as on the Agenda's Day, Week and Month: one you unticked there or keep hidden, or every list outside a set you chose; the hours never do. What you tick holds until your working hours change. A list you only read stays as it is: its tasks open for reading.

## Search, and changing several at once {#search}

**List**, the last tab of the Agenda, lists every event whatever the hour, and the task list lists every task: each searches and filters by itself ([above](#list-board-timeline), and [the Agenda](agenda.md)). Words are found in the title, the notes or the place, each word somewhere, accents and case aside. What comes is listed first, the soonest first, then the past, the newest first, then what has no date. A tap opens its card.

**Agendas** narrows both lists to the agendas it ticks. When it leaves out something the Agenda's list would have shown, a line under the list says so ("Two matches in agendas not ticked."), and **Show them all** shows them for as long as you stay on the list; **Back to the agendas ticked** returns to them.

**Changing several at once**, in the task list and the Agenda's list: **Select**, in their **⋮**, puts a box on each row; a click or a tap on a row then picks it or lets it go. The bar takes the place of the search and the filters, so that nothing moves, and says how many; **×** on it lets everything go. As shortcuts, **Ctrl** with a click picks a row, **Shift** with a click every row from the last one picked, and on a touch screen a long press picks; each turns **Select** on. The bar changes all of them in one act: **Project**, **Type**, **Importance**, **Category**, **Day…** (a task's date asked, its hour kept; an event moved to that day at its time), **Status**, **List or calendar**, **Done**, **Delete**. **Undo** on the status line puts everything back; a deletion waits ten seconds, as one does. What a batch leaves as it was is said, each with why: a meeting with others (change it from its card, which tells its guests), a calendar or a list you only read, a repeating event moved to another day (from its card), a list that would not keep all of a task.

## A task, open {#a-task-open}

A task opens in its card on the right, beside the list (on a small screen, it takes the page), from any view and from the [agenda](agenda.md): a click on it, **Details** in its menu (right click, or a long press on a touch screen), or **Details** on Now's card. Nothing starts until you say.

**The card's width is yours to set**, on a computer: drag its left edge, where a short grip shows. With the keyboard, press Tab until the edge is outlined, then ← makes the card wider and → narrower, four times as far with Shift; no letter key does anything there. A double press on the edge, or Enter, gives the card its own width again. The width is kept on this device, one for each size of window, between a phone's width and a strip of the page kept in view. Every card opens at that width, a task's or an appointment's, from Tasks, the Agenda, Projects, Search or a message's ties. However wide the card, its notes keep a line of about 75 characters, which reads well. On a phone, the card takes the whole page, as before.

The card shows what the task has, never the fields it could have. Three parts stay where they are while the rest scrolls:

- **At the top**: **‹ Tasks**, which goes back (to the card you came from, when you opened it from another), then **Start**, **Done** and **Put off…**, each with its words, on a phone too. **Put off…** opens four lines, each saying what it does: **Not now** (later today), **Not today** (back tomorrow; absent when the task is [not negotiable](#not-negotiable)), **Do at…** (choose the time: [pinned to a time](#pinned-to-a-time)) and, set apart, **Give up** (kept struck out, out of the plan; **Open again** brings it back). Giving up says so on the status line, with **Undo**, which also puts back its time blocks; on a task that comes back, its words say it will not come back; on a task with steps, its open steps are given up with it, and the line says how many. A task with steps has no **Start** nor **Done**: its steps are started and done one by one. A task done or given up has **Open again**.
- **Its title**, always in sight: whole when the card is at its top, on two lines at most once it scrolls, so that what the task is stays before you at the end of a long description. The time spent follows its last word, in grey: "12 min spent"; on a task that comes back, today's turn only ("8 min today"). It hides once the card scrolls, and shows nothing when no time was spent. A tap on the title writes it in place.
- **At the bottom**, the links toolbar: **Add** makes something new tied to it, of any kind you make in Sioul (**An event** as long as its estimate, **A note**, **A message**, which starts a draft to the people it involves, **Time spent on this task**, a paper, a payment…: [Making something new from a thing](ties.md#add)); **Link to…** ties anything else; **Links**, with their number, shows the whole chain, what those things are tied to as well ([Ties](ties.md)); **Delete**, set apart, with **Undo**. On a phone they are icons alone, their words said by a screen reader and shown at a long press; on a computer, each icon has its word. The same toolbar ends every card: an appointment's, a note's, a contact's, a project's, a message's, a person's, a budget's, a payment's. Where something cannot be deleted from there, **Delete** keeps its place, greyed, and a press says why.

Between them, in one scrolling area:

- **Its pills**, always in the same order: what files the task first, its **list** (hidden when you have one list only), what it is **for** (its mark shows the domains said: three wedges, work, admin and leisure, each in its colour, and household at the centre; the pill's word says them too), its **importance** (a faint **Normal** until you say otherwise, and on a phone in ⋮ until then: [below](#importance)), **Chore** or **Self-care** (a faint "Chore or self-care" while you have not said; **Don't say** takes it away; for a task that comes back, it is said for today's turn only), and its **category** (a faint "Category" while it has none: typed, or chosen among those in use, as for contacts and mail; a task with several shows each, a tap changes that one, and **No category** takes them all away, with **Undo**); then its time: how long it takes (lengths only, or **Another length…**, which also holds a long version: then the pill reads "Short, 20 min" or "Long, 45 min", the one for today, and its menu chooses; self-care takes the long one unless you choose), its date asked or how it comes back, and **+**, which adds a detail. A tap on a pill changes it where it is. The pill of the date holds the date asked and its hour ([A date asked and its hour](#a-date-asked-and-its-hour)), the day it can start, how it comes back and, for a task that comes back, what a tight day does to its turn (**It waits for a day with room**, or **This turn is skipped**), and **Not negotiable**;
- the appointment it prepares, with when to leave under it ("Leave at 13:10 · Bus 24"), and its time when it is pinned;
- **its description**, with its list to tick: a tap on a box ticks it, and the card stays where it is. **Edit the notes** under them, a double tap on the words, F2 or Enter on them, or **+ ▸ Notes**, writes them in place, as they are, in Markdown, with [their formatting](notes.md#formatting-a-text) above them and **Back to reading** under them; Ctrl+Enter or Escape goes back to reading too, saved, the keyboard on **Edit the notes**. What you typed is kept as you leave it, with **Undo**, and the task as it was goes among this device's earlier versions (Settings ▸ Sharing ▸ Show earlier versions), to put back later; an empty field never writes over notes unless you emptied them yourself. When the notes changed meanwhile on another device, its ticks are kept on what you typed, and any other change is said, its **Undo** bringing the other version back. Closing the window or quitting keeps what you were typing;
- what it says of itself: what it waits for and frees, where you stopped, when it was done;
- the details it has, each changed where it is: **its steps** in their order (each can be ticked here; under a step that starts a wait, the wait, "then 30 min, at most 1 h", and once it is done, until when at the latest under the next one; when every step has its length, the minutes of work and the time they take in all, "45 min of work over 26 h", and, if a step with a longest time would come during an appointment or your night, when to start so that all of it fits; with a mouse, drag a step to another place; its menu, a right click or a long press, offers **Move up**, **Move down**, **Note time…**, **Break this step down**, **Make it a task of its own** and **Fold into the list**; on the keyboard, Alt+↑ and Alt+↓), **what it waits for**, each wait with its gap ("two weeks after it", and **Then wait** for the next one added), the people it is **Assigned to**, its **Project**, the time **Before** and **After** it (to get ready, get there and come back: kept free around it in your plan, never counted as a pause), what it costs and what it gives back ([below](#what-it-costs-and-what-it-gives-back)), **Where and when** (its place, with its address and **Directions**, as an event's ([Agenda](agenda.md#status-map-directions)), **Only while it is open** with its office's hours, **In daylight** and **In dry weather**: [below](#offices-have-hours)), **Billed** ([Time](time.md)), its **Kind**, **Busy while I work on it** ([above](#starting-and-stopping)), its supplies. A detail it does not have is a line of **+**, and shows only once chosen;
- **its first three ties**: the mail it came from, its notes, the people, the drafts, the project, each opening where it lives, then "and 2 others", which opens the whole chain.

Another **List** moves the task there; when that list would not keep everything (Google Tasks keeps less), Sioul says what, and asks first.

Anything can become a task: a message, a line of a note, an event to prepare.

## The end of the day {#the-end-of-the-day}

**Work done**, at the foot of Now, ends the work day, early or not. It opens a short sheet first:

- what you said of the morning, and what the plan did with it: "This morning: haze. The plan kept a lighter day.";
- **The day felt:** light, usual, heavy, or gave back;
- **The mix:** too much, about right, or too empty;
- a note if you like, in Markdown, with **Preview**;
- your notes on the last days, folded, in the words you used then.

Every answer is optional. **Work done** closes it with no answer as well as with one; **Not now** changes nothing. Nothing asks whether to stop, and nothing compares what was planned with what was done. "Undo" waits in the status line.

Then a short screen, read in ten seconds, says:

- when work comes back, and that the rest of the day is yours;
- what got done or worked on, if anything was;
- that everything else has its place;
- the first step when work comes back, which you can say your own way ("After breakfast, open the form");
- a date asked before then, if there is one, with **Ask for more time**, which writes a draft to the people the task involves for you to read and send (nothing is sent by itself), or you leave it;
- and what still gets through: one-time codes, and messages from the people you marked as close.

There is no count of what was not done. The next working day opens on that first step. Until then, work rests ([quiet time](hours.md#quiet-time)).

**At the end of your hours**, the status line offers **Work done**, and one quiet notification says "Work hours are over", once, never while you sleep or during a meeting. On Linux and on Android, the notification has **Work done** too; on a Mac and on Windows it has no button, and a click on it brings Sioul forward (on Windows, opens the same sheet). Pressed once the day turned (05:00), it opens nothing. On Android it comes on time only with "Alarms & reminders" allowed (Settings ▸ Devices, this phone's card, or This tablet): without it, it mostly does not come. A day that ends without the button closes as usual; its review stays offered until the evening.

**At any hour**, two buttons at the bottom of the places close the work day, **Work done** (a ticked list), and the whole day, **Day done, before sleep** (a moon), one under the other. The status line offers each only at its time; these buttons are always there, on a small screen in the places' drawer. On a computer, the menu of Sioul's icon in the system tray (on a Mac, in the menu bar) has the same two.

**Before sleep**, **Day done, before sleep** looks back over the whole day: work, admin and leisure ([Health](health.md#before-sleep)).

Your answers stay on your devices, in plain files, and travel sealed with the sharing's **Time** part. The mix is what the plan learns from: which days went fine, which were too much. Nothing is shown as a score.

## Where tasks live {#where-tasks-live}

Tasks are standard tasks, in task lists on your calendar server: your phone and your other programs see them. Sioul writes what ties them together (steps, waits, links, kinds) in the standard's own terms, so that a program which keeps what it does not use keeps it too. A task pinned to a time has its block in a calendar, as an ordinary event, tied to the task both ways.

Few other task apps understand waits between tasks. Most show a wait as a step of the other task, and some, when you change such a task there, turn the wait into a step for good, or drop it. Which apps keep what: [Works with](compatibility.md#other-apps-on-the-same-accounts).

Google Tasks keeps less: a list there greys what Google does not keep (a day to start, a length, a project, a kind, waiting for another task…), with why. A list can also live on this device only.

## In quiet time, and while you sleep {#in-quiet-time-and-while-you-sleep}

In quiet time ([Hours](hours.md#quiet-time)), **Now** keeps only what fits now: in leisure and during a meal, what is yours; work waits for work to come back. The other tabs show everything, whatever the hour. A task you make on the Tasks page stays in view on Now until you leave the page, whatever the hours, and its row says when it comes back: "Out of these hours: back tomorrow at 09:00."

While you sleep ([Hours](hours.md#sleep): the night from winding down to waking, a nap), **Now** waits behind one sentence, "Sleep: nothing disturbs until 07:00.", and **Show anyway**. The tabs stay in reach: **The day**, **List**, **Board**, **Gantt** and **Search** show everything. On Now, **New ▾ ▸ A task** shows it anyway, a new task's form open. Task reminders wait too, for waking.

## With an AI agent {#with-an-ai-agent}

An agent you connect ([Using an AI agent](ai-agent.md)) reads your tasks while **Tasks** is on **Read only** in **Settings ▸ AI agents**: the next step and why, the day laid out, every open task in the plan's order. It sees a project's tasks only once you open that project to agents.

On **Read and change**, it adds tasks and marks them done. When you ask, it also changes, deletes or moves them, their steps and their list to tick, and your routines, with **Undo** in the window. What it does with what it reads is up to the agent.

## Going further {#going-further}

### Pinned to a time {#pinned-to-a-time}

**Do at…**, in a task's details, pins it to a day and a time: its block, an event of its own, goes into a calendar of the task's own account, never another account's: the calendar the Tasks ⚙ names, when it is on that account; else "Planned tasks" beside the task's list, if you have one from before; else the calendar new events go into, when it is on that account too (for a list kept on this device only, a calendar of this device). With none, the time stays on the task itself, and Sioul says where to choose a calendar. Sioul never makes a calendar by itself, on a server or on this device, since your account may have no right to make one: to give blocks a calendar of their own, make it in Agenda ⚙ under the name you choose, then choose it in the Tasks ⚙. It lasts as long as the plan lays the task, unless you say otherwise. It shows in every calendar, your phone's too, and the task and its block are tied both ways. Its details then show a pin and when, under its title: "Pinned: Thursday 8 October, 10:00–10:30". A click there opens the block in the Agenda; its menu (**⋮**, a right click, a long press on a touch screen) offers **Move…** and **Let the plan place it**. In the list and on the board, its row shows a small pin and its time; Now shows the pin when the next step is pinned, and the day marks its step with one.

- **The plan lays the task in its block**, whatever else is there, and what else fits around it. The block counts once, as the task: never as an event besides.
- **Move it** with **Move…**, by dragging the pinned step in [the hours](#the-hours), or by dragging the block in the [Agenda](agenda.md#tasks-pinned-to-a-time) or in any other calendar program: the task follows, at the next sync for another program. Delete the block anywhere, and the plan places the task again.
- **Let the plan place it** takes the block away; **Undo** waits ten seconds.
- **Its day and its hour** are set as an event's are, with the keyboard alone or the pointer alone ([A day and an hour](agenda.md#a-day-and-an-hour)).
- **The block passes and the task is not done**: the plan places it again. The block stays in your calendar as it was; nothing is said, nothing counted.
- **Done or dropped**: a block still to come goes, its time freed; one under way ends then; one over stays, the record of when the work was done. A task deleted takes its blocks to come with it, and **Undo** brings both back.
- **A repeating task**: a block pins one turn; the next turn is planned as usual.
- **No alarm in the block** unless you ask for one in the Tasks ⚙: Sioul reminds you of it as of any event, and a phone would remind you twice.
- **The block keeps the task's title**, changed with it.
- **Your meals** move past a block as past any event.

### A list to tick {#a-list-to-tick}

A list to tick and steps cut one piece of work smaller. A matter that also brings mail, people, appointments or money, and that stays open while you wait, is a [project](projects.md#what-a-project-is).

A task's notes, or an event's, can hold a list: what to bring, what to check. Write it in the notes as lines that start with a box, `- [ ] Carte Vitale`, or press **To tick** above the notes, in the card and in the event's form ([Formatting a text](notes.md#formatting-a-text)). Notes can hold several lists, with your words between them. A line that ends with a colon just before the items names their group ("Bring:", "Check:"); lines indented under an item are its detail.

- **Tick it where you read it**: in the task's details, or the event's under **More**, a tap on a box, or anywhere on its item's words, ticks it, and another takes the tick away; a link inside the item still opens. Its menu (right click, or a long press on a touch screen) also says **Not needed this time**, which is neither done nor missed.
- **A task's box shows its tick at once**, in its card and in an appointment's **Bring**: the tick is written in the background, in its turn with the task's other changes, and the status line says it with **Undo**. Only the cards that show the task read it again; the lists, the plan and the agenda stay as they are, since a tick changes none of them. When the tick cannot be written (the list changed in the meantime, a list you can only read), the box goes back as it was, and the card says why, with **Try again** and **Leave it**.
- **Nothing counts it.** An item is not a task: it is never planned, never late, never asked about. To make something a step of its own, add a step.
- **Other programs show the list as it is written**, a line each, "- [ ] Carte Vitale"; there, you can tick an item by typing an x between the brackets.
- **Ticked on two devices at once**, each change is kept: two devices ticking, unticking or rewording different items never lose either, and a box unticked on one stays unticked. When both changed the same item, the later change wins, and the other version goes among the earlier versions.
- **An item can become more**: its menu offers **Make it a step** (a step of the task, after its steps, its tick kept) and **Make it a task** (a task of its own, tied to the task or the event that held it).
- **Only your own lists tick**: an invitation's notes, or a list you can only read, show their boxes as they are.
- **In a Google Tasks list**, notes hold 8,192 characters at most: Sioul says so before they would be cut, and keeps what you typed.

### What it costs, and what it gives back {#what-it-costs-and-what-it-gives-back}

Four tiles, in a task's form and in an event's, two by two (one under the other when narrow): **Thinking**, **Feelings**, **Worry** and **Body and senses**, then **Gives back** under them. Each takes a number from 0 to 10, as you feel it, and asks a question in small print about what counts:

| Tile | What it asks |
|---|---|
| **Thinking** | Deciding, many things to hold in mind, something new to learn? |
| **Feelings** | Talking to someone, being judged or disappointing someone, a painful reminder? |
| **Worry** | A deadline, an answer you wait for, a risk of getting it wrong? |
| **Body and senses** | Moving, standing, noise, crowds, screens, travel? |
| **Gives back** | Will it give you anything back: rest, joy, meaning? |

- **A tap sets a value.** Each gauge has a small cell for 0, then ten cells for 1 to 10: tap the one you mean. Tap it again and the tile is **unsaid** again. 0 is a rating, not a blank: it says *nothing*.
- **With the keyboard**, Tab goes from tile to tile; a digit gives 0 to 9, **+** or **=** gives 10, the arrows go up or down by one, and Delete clears.
- **A word beside each number** says what it means, as on the scale used to rate effort in sport and in pacing: *nothing*, *very light*, *light*, *moderate* (3 and 4), *hard* (5 and 6), *very hard* (7 to 9), *the most*. What gives back goes from *nothing* through *a little*, *some*, *a good deal* and *a lot* to *the most*.
- **What you said before.** When you said how this task went the last times, or tasks of its kind ([How was it?](#how-was-it)), the unsaid tiles show those values faintly, and a line says where they come from. **Looks right** takes them all; a tap on a tile sets that one alone. Nothing faint is kept until you choose it.
- Each value is kept as you give it. Once a cost is rated, **What it takes** follows the ratings, shown rather than chosen: *light* when no cost is above 3, *the usual* up to 6, *heavy* from 7; *it gives back* when the gain is 5 or more and no cost is above 3. That is how the plan counts the heavy tasks a day can hold ([How is today?](#how-is-today)).

Feelings count when you have to hide or carry them, not only when they are sad; worry counts the dread before and after, not only during; the body and the senses count standing, noise, light and crowds. The questions ask about what stirs feelings rather than which feeling it is, for whoever finds feelings hard to name ([what the research says](../dev/research.md)).

### What there is to pay {#what-there-is-to-pay}

A bus fare, the laundromat, a fee: **+ Detail ▸ To pay** on a task, **+ ▸ To pay** on an event's card.

- **Type a sum in one go**: "2.10 bus", "about 6 laundromat", "CHF 12 train". Enter adds it, and the field is ready for another. A press on a line changes it; emptied, it goes.
- **How it is paid**, at its right: not said, in cash, by card.
- **The money to have on you** is said where you already look: in the evening, once today holds nothing more, for tomorrow; at the top of the day; and in the event's own reminder. It counts what is in cash and what you left unsaid, never what is by card.
- **A task that comes back** keeps its sums from one time to the next.
- On a meeting with other people, the sums stay in your own file: no guest sees them.

Sioul never guesses a sum from a title or a place. A list kept on Google Tasks does not hold them.

**In your budgets, by itself.** When the task or the event belongs to a project that has a budget, what there is to pay is planned there, on its day.

- The line follows: the day moves, the sum changes, the line too. Set the task aside or cancel the event, and it goes.
- Once the task is done, the line waits for your bank's, which joins it.
- What is in cash is left out: the withdrawal counts it already.
- A line you change or remove yourself is left as you made it.
- An event that repeats is not planned. A task deleted for good leaves its line, which you remove in the budget.

Two rules do it, one for tasks, one for events; each can be turned off in [Rules](rules.md).

### A call to make {#a-call-to-make}

A task of the type **A call** has **For the call** in its details: open it before you dial.

- **To say first**: who you are and what it is about, in a sentence to read out. To use your own words, write a note named "Opening of a call" among [your ready sentences](contacts.md#in-writing).
- **My references**: the numbers you will be asked for, taken from the contracts and letters tied to the task or to its project. A press copies one.
- Your questions and what was said go in the task's notes.
- **Confirm in writing**, once it is done, opens a message to the same contact with the day and what your notes say. A question left unticked stays out. You correct it, and you send it.
- To find it again the next day instead, turn on **A call done: confirm it in writing** in [Rules](rules.md): each call you finish makes a task to write to the same contact.
- **An appointment with a public service: write to it first**, off too, makes a task a week before the appointment: say in writing what you need, before you are there.

Sioul does not make the call, listens to nothing and sends nothing by itself.

### How was it? {#how-was-it}

When a task is done, the status line offers **How was it?** for a moment; a done task's details offer it too. It opens the same tiles, a thin mark on each gauge where you foresaw it. Only what you tap is kept, as felt, beside what you foresaw; the rest stays unsaid, never copied from the forecast, and nothing faint is offered there. Ignore it and nothing changes: it is never asked again, never counted.

### Offices have hours {#offices-have-hours}

A task marked **Only while it is open**, under **Where and when** on its card, is proposed only while its office is open, and planned only on its days, never on a public holiday Sioul knows. On a Saturday, the next step is one you can do. Its office's hours are, the most specific first: those typed on the task, with a lunch break; else those on the card of the first office it involves that has some, the hours it answers the phone for a call ([Opening hours](contacts.md#opening-hours)); else offices' usual hours (Monday to Friday, 9:00 to 17:00, unless you change them in the Tasks ⚙). Its panel says which it follows and whose, with what is true now ("Tax office: open until 12:00"), its hours day by day, **Its card** and **Call**. A task you tie to a card with hours (its place, or the office a call or an outing is tied to) is ticked **Only while it is open** by a preset of the rules, **A task follows its place's opening hours**, said once with **Undo**; so are those already tied to it when you give the card hours in Sioul (typed, looked up or picked on the map), never when its hours come from another program. Untick it and it stays so, whoever ticked it, its panel saying that it does not follow them, with **Follow them** ([Rules](rules.md#presets)). On an office's card, **Call back…** makes such a task in one press.

### Where you are {#where-you-are}

Say where a task can be done, and it waits while you are somewhere else. You give it no hour: you do it in your own time, and the place only says whether it can be done now.

- **A task's place**: on its card, under **Where and when**, its place. Your own places are listed as soon as the field is empty, with **With a computer**, for what needs a screen and a keyboard wherever they are. **Another possible place…** adds one more of them: any of them will do. **Anywhere: take its place off** removes it.
- **Now says where you are**, how Sioul knows it and since when: you said so, one of your devices saw it, or your hours suppose it. **I am here…** says another of your places, or none of them, until your hours change or a device sees you arrive elsewhere. **Let my devices say** takes it back.
- **What waits** is counted in one line on Now. A task that [cannot wait](#not-negotiable) stays in sight, with the place where it is to be done. When Sioul does not know where you are, nothing waits.
- **How your devices know**: on your own page in [Contacts](contacts.md#your-places), **Add the Wi-Fi network of this device** tells Sioul that this network is that place. A computer on Linux looks while you use it. A phone looks while Sioul is on its screen, never in the background, once you let Android give it the precise location.
- **Where you usually are**: in [Settings ▸ Hours](settings.md#hours), each range of hours can say where you usually spend it, and **At every other time, you usually are** says it for the rest. The plan then lays no task in hours spent where it cannot be done.

No position and no network's name leaves your devices for any service: they tell each other only which of your places you are at ([Privacy](../privacy.md)). To set all this aside, take the networks and the positions off your places.

### In daylight, in dry weather {#in-daylight-in-dry-weather}

Under **Where and when**, beside its place: **In daylight** lays a task between sunrise and sunset, less half an hour at each end, worked out on your device for the weather's place, with nothing asked of a server. **In dry weather** lays it only in hours the forecast says dry, with **Still dry after it** for what must stay dry a while (a wall painted, the laundry hung out). Dry means, unless you change it in the Tasks ⚙ ▸ **In dry weather**: a chance of rain under 30 %, no rain falling, 3 °C or more, gusts under 40 km/h. The forecast is the one the weather shows, read hour by hour over three days, then by the day; with no forecast, or one older than twelve hours, nothing is held back. When no hour fits before its date asked, the task is laid on that day at the least bad hour, and its card says so once. **Now** holds such a step back while its conditions fail, the line under the day's weather saying when they hold again; offered, its reasons say until when ("Dry until 15:00"). A preset of the rules, off until you turn it on, tells you when a new forecast leaves a task no dry hour in the next three days ([Rules](rules.md#presets)).

### If you want, and when you say so {#if-you-want-and-when-you-say-so}

A task tagged `joy` is offered under **If you want**, never proposed as the next step. One tagged `someday` waits at the end of the list, under **When you say so**. Neither takes room in the plan.

### The plan {#the-plan}

- **The order**: a task never comes before what it waits for. Tasks that wait for each other in a loop are said, calmly: "These wait for each other: … One of them has to go first."
- **A wait of minutes or hours**: a wait that is not a whole number of days ("30 minutes after", "an hour and a half after") ends at its hour, counted from the moment the step before was done. Until then the next step waits, and its card says until when: "Waits until 14:10". Meanwhile the day lays other tasks in the gap. A step that waits half an hour after another of the same day is laid half an hour after that one ends. A wait of whole days keeps its day, from its first hour.
- **The next step**, among the tasks free to start: the one you started; then the one whose date is behind or within two days, counting the work behind it, or that would be missed otherwise; then what is **Important**; then the one whose date comes soonest; then the one that frees the most others; then the smaller one. What **can wait** comes after all of them ([Important, normal, can wait](#importance)).
- **An appointment and its steps**: a task can prepare an appointment ("Going to the doctor" for the appointment "Doctor"): on the task's card, **+ ▸ Frees something else** finds the event by its title, among tasks and appointments; on the event's card, **+ ▸ To do before** finds an open task or makes one, as many as needed. "Make it an appointment" on a task with steps keeps the task and ties it to the new event. The task's date asked becomes the moment the appointment starts (its day for a whole day), and follows it when it moves, never set before the day the task starts. A step with a start of its own goes by it; another waits for the appointment's day, unless it, or a bigger step it belongs to, or the task itself, has an earlier date of its own: then it is free now, to be done by then. The appointment cancelled, the tasks that prepare it are cancelled with it, their open steps too; a step already done stays done. Sioul says it once, with **Undo**, and opens them again if the appointment is back before its time (the **Rules** page has a switch for each). An appointment deleted counts as cancelled (a meeting its organizer cancels leaves your agenda too), and so does one time of a repeating appointment, for what prepares that time alone. Moved to another agenda, it cancels nothing. × beside the appointment unties it. An invitation never changes: the tie is written in your task alone. A task of a Google Tasks list cannot be tied: Google would not keep the tie. A step can come **After the appointment** (its menu in the task): it is laid once you are back, and says itself under **Coming back** in the appointment's card. Once the appointment is over, the steps before it still open are set aside quietly, never marked done; the steps after it stay, and so does a step with a date of its own, a start or a time, and one added once the appointment was over. Moved later, it gives back what it set aside. The appointment's card lists what it set aside, under **Set aside after it**, each with **Bring back**; so does the task list with **Done too**, the appointment deleted since included.
- **Steps** of a task come together, in the order you gave them: the first one you can do now is the next step. The order never makes you wait: you can tick a later step first, and nothing says it was out of order. To make a step wait for another, give it a wait. A step without its own length counts five minutes, and short steps of one task that follow each other are laid back to back, with one pause after them. Other programs that know this order (Nextcloud Tasks, Tasks.org) show your steps in it too. A task without a length of its own is done with its last step: "Done. “Going to the doctor” is done too.", with **Undo**. One with a length of its own keeps its own tick.
- **The days**: each task goes into the first days with room. The room is your hours, each kind for its own tasks: working hours for work, hours for your admin for your admin; leisure has no hours, so what is only for leisure takes no room and waits for none ([Hours](hours.md)). Events are taken out of it, with their **Before** and **After**, and five minutes before and after each; not an event marked free in its calendar (shown as available), nor an invitation you declined, which still show in the agenda; each step leaves five minutes after it. A task's own **Before** and **After** take room with it. Your meals, naps and night are kept free too ([Health](health.md#meals-rest-and-sleep)). A step of up to an hour is never cut; a longer one is cut into parts of a quarter of an hour at least. A task with a **Before** or an **After** is never cut: it goes whole on a day whose room holds it, or gets a day of its own. Without any hours set, the room is Monday to Friday, 9:00 to 17:00. Each task takes its corrected length ([How long things take](time.md#how-long-things-take)), and each day keeps some time free for steps running long, and half an hour for you. Today's room starts now, and haze or fog make it smaller. Days off, and today once closed, have none.
- **Your dates stay yours.** The days the plan gives are worked out again each time, and never written into your tasks. Only what you set is kept: a day to start, a date asked, an order, and the times you pin tasks to, as events in your calendar.
- **Always up to date**: the plan is made again at once whenever something it depends on changes (a task, its estimate or the time noted for it, an event, a meal or the night, your hours or days off, the day's weather, **Work done**, what your other devices or a sync bring), as well as when Sioul starts, every twelve hours and at midnight.
- **Adaptive or steady**, in the Tasks ⚙, **How the plan follows changes**. *Adaptive*, unless you change it, is the plan above, made again at each change. *Steady* keeps today's order as it was first planned, on every device: a new task, a date that moves or a step running long change the days after, not today's order. Only a step that must start today for its date to hold comes before it; a step done, put off with **Not now**, or waiting leaves its place. Now then says "Today's order stays as it was first planned.", with **Plan again**, which plans today anew from now. Tomorrow starts afresh.
- **When a date will not hold**, the date's pill on the task's card turns warm and its editor says so: "At this pace, the plan ends after 30 October. Doing it sooner, making it smaller or handing it over would keep the date." Near a date asked, Now says how much fits: "Until Wednesday 7 October: about 30 min of steps, 3 h of room." When the date is already behind, the editor says only that.
- **Household chores first in their hours**: once you set [Hours for household chores](settings.md#hours), the chores take them before anything else, and work and admin use what is left.
- **When today gives a task no time**, the date's editor on its card says why: no hours are set for it, the day is closed, its place is not open long enough, the day already holds enough, no moment is long enough, or its hours are already taken.

A reminder comes, once, two working days before a date asked (**Dates asked: working days before**, in Settings ▸ Reminders), and when a wait is over (**A wait over**, in Settings ▸ Reminders too, with a door in the Tasks ⚙). A computer tells these two while Sioul is open or, if you ask, with its window closed, and a tablet tells them too. A phone tells a wait over, at its end, Sioul open or not; its card on the home screen lists the dates asked instead ([Settings](settings.md#reminders)).

### What a day holds {#what-a-day-holds}

The plan also learns, from your own days, how much a day holds for you: in thinking, feelings, anxiety, body and senses, and in all. It is a planning aid, nothing more: it measures nothing about your health and says nothing about you.

- **Where it starts.** Until your days say more, a day holds what it held before: your hours of usual work, and two heavy steps. **Lighter** or **Much lighter**, in the Tasks ⚙, start below that: to start again after a hard time, or with an illness that limits energy.
- **What it learns from.** The days whose end you described ([The end of the day](#the-end-of-the-day)): too much, about right, too empty. A day you did not describe counts for nothing; it is never taken as light. What each day held is counted from the costs you gave, or from what you felt when you said **How was it?**, times the time it took, half an hour at least for anything.
- **How it moves.**
    - A day said **too much** after a full day lowers what a day holds at once, by a fifth, on what was full.
    - It rises only after a week of days that went well and were full, by a tenth at most.
    - Three days too much in a week hold it where it is for a while.
    - No day is planned heavier than the heaviest one that went well in the last month, and a little more.
    - Light days that went fine say only "at least this much": they never lower it.
- **How the plan uses it.** Each day is filled to a little less than it holds, after its appointments. The days before and after a heavy appointment hold less. A step too heavy for what a day still holds goes to another day; one heavier than any day gets a day of its own.
- **Even days**, in the Tasks ⚙: the week's load spread so that each day holds about the same, rather than full days and empty ones. Off unless you turn it on. With an illness that limits energy, see also [Health](health.md#even-days).
- **What gives back** has a minimum too, learned from the days you said were about right. The slots of time for you stay whatever it is, and the end of the day says in words whether the day gave back.
- **In words only.** When a rule changes today, a line over the day says why: "Today holds a little less: yesterday was too much after a full day." Never a number, a percentage, a gauge or red.

How each rule is set, which numbers come from research and which are guesses still to check: [What a day holds](../dev/capacity.md).

### Routines {#routines}

A task ends: **Done** closes it. A **routine** comes back: the dishes, the wash, the rent, the piano. **Done** ends today's turn, and the routine rests until its next one. Nothing closes it but you, with **Stop this routine**.

- **The tab Routines**, the third of Tasks, lists them: **Today**, with the sum of what today's turns ask, each ticked done in one press; **At rest**, each saying when it comes back ("back tomorrow", "when I want, last time Saturday"), with **Plan…**; the stopped ones, folded; and **Suggested**, the routines Sioul offers under their headings (linen, everyday cleaning, deep cleaning, home, kitchen…), each taken with **Add**. With no routine yet, the suggestions are the whole page; later they are folded, and a search unfolds them. **New routine** opens a card for one of your own: a title is enough, and it comes back when you want until you give it a rhythm. Its head has the search, the list's Domain and Category, and a State of its own (To do, At rest, Stopped).
- **Its rhythm**: every so many days, weeks or months, on fixed dates or since the last time; or **when I want**. A delay can follow the season: "every 2 to 4 days, by the season" for a ferment.
- **Not done on its day**, a routine does what you said once: it **waits** (the same turn stays open), it is **skipped** (when its day is over it goes, and nothing is written or said: a shower not taken is not owed the next day), or it **adds up** (its turn grows with each day that passes: "about 30 min", never "three days late", up to a ceiling, and you correct it with one touch).
- **Enough for today**: once you worked on a turn, **Not today** in **Put off…** reads **Enough for today**, and what is left waits, adds up or goes, as the routine says.
- **Do it again**: a routine done today offers **Do it again**, one more turn today (two washes); its rhythm does not move.
- **Plan…**, on a resting routine's row, on its card, or a press on the grey line under one of today's, plans one run of it. **What for?** says what this run is for ("T-shirts"): it shows wherever the run shows, and goes when the run is done. In a shared list it is in the shared file, so the others see it. **All done by** takes this evening, tomorrow evening or a day's evening. Both are optional, and no hour is asked. Sioul counts back through the steps and their waits and says before when to begin, or the earliest end when that evening is too close. It is the routine's own run: near the usual one, it takes its place; far from it, the usual one stays. The panel says which. **Take the plan back** undoes it.
- **Not today**, on a run planned for an evening still to come, puts it off to tomorrow: the evening, what it is for and its steps stay. On that evening's own day, the run stays in your list, late, and Sioul says so.
- **First runs are spread**: a suggested routine says the day its first run would get ("first time on 23 January"), the day with the least to do within its rhythm. Once it is added, the line that says so offers **Undo** and **Another day…**. Routines you have never move by themselves: when three or more never done fall on one day, **Spread out** moves them, with **Undo**. A first day you chose yourself stays where it is.
- **▶ Step by step**: a routine or a task with steps or a list to tick plays them one at a time in a small window on top: the step, "Then: …", **Done**, **Open**, **Skip**, **Stop**. A line with minutes ("10 min Open the Porch") has a timer; a line without has none. On a task's step, **Time this step** counts its minutes if you want: it never starts by itself, and moving on or closing stops it, its minutes kept. **The admin hours' sequence**, made from what is there each time, is under **Your admin** in the tab, with ▶ alone.
- **Its time**: the minutes of each turn, its steps' together with its own; the wait between two steps (the machine runs) is never counted. A turn ticked without a timer counts its usual length, marked estimated; when some steps were timed, those ticked without a timer count the length you gave them, marked estimated too. Each step's card says how long it usually takes, from the times you timed it. The [Time page](projects.md) gives the routines' time by domain, household first.
- **The bins** follow the collection days, not a rhythm of their own. **Add** on **Put the bins out and back in** opens **Collections**: either your town's calendar address, or the days by hand (a name, a day, every week or every other week, this week or the next, an hour), then **Out the day before from** (19:00) and **Back in by** (10:00). Sioul makes an agenda of the collections on your devices (never on a server), two routines of the household, **Put the bins out** and **Bring the bins back in**, and the two rules that call them for each collection: one **Put the bins out** per collection, its bin a box, so two bins the same day give two tasks, each done before its own collection; the collections in their one category, **Waste**. **Bring the bins back in** waits for that collection's **Put the bins out**: no bin went out, nothing to bring back. A turn not done goes quietly once its time is over. **A fine applies**, off unless ticked, makes **Bring the bins back in** ring half an hour before its time. Everything it made stays yours to change: the days in the agenda, the times on the Rules page, the ring on the task.
- A routine has no project unless you give it one: its domain stands for it. A project has an end, and a chore has none ([What a project is](projects.md#it-has-an-end)). Sequences made before are routines now, their steps as a list to tick, said once with **Undo**.
- **A cooking and its meal**: **Cook…** in a meal's menu, on the Health page, in the agenda or on the meal's card, takes one line ("Gratin") and makes a task tied to that meal on its day. On a task's card, **Before: Dinner, today** says its meal; a press offers today's and tomorrow's meals, each day's meal for a routine ("Dinner, each day"), and **Remove**; **+ Detail** ▸ **Before a meal** ties a task that has none. The plan lays the cooking in the time the meal keeps for getting it ready, ending when you start eating, and that time is no extra room taken: a longer cooking starts earlier, never over another meal, the night or an appointment, and two cookings for one meal come one after the other. When the meal moves, its cooking moves with it. When a day's meal is off, over or eaten early, a cooking tied to that day becomes an ordinary task; a routine's turn waits for its meal, and goes with it once the meal is over, without a word. A meal keeps its name when another is added or taken out: a cooking stays with its own meal. **I'm eating** ends a cooking you started (its timer, or **Started**), by a rule you can turn off; one never started is left as it is. Only your own cookings follow your meals: a task of someone else's in a list you share never does. The meal itself never moves, never shortens and never gets a task because of a cooking.

#### Why it works this way {#routines-why}

- Work that comes back is a different kind of work: it is used up as it is done and never ends. A list that marks it as late counts what was not done, and a count of misses makes people stop (Silverman & Barasch 2023); one missed day does not harm a habit (Lally et al. 2010). So nothing is late, nothing is counted against you, and what waits is said as work to plan, in minutes, with "about".
- Keeping track is work people drop (Epstein et al. 2015): the time comes from the tick, never from a duty to start a timer.
- That a growing length in minutes is felt as calm was not tested: a design choice of Sioul's, which you can turn off on each routine.
- A meal is not a task (Kinnaird et al. 2019: for autistic people, planning and doing things in order is a barrier to eating, and meals are skipped when energy runs out): a duty raised by each meal would add a thing to fail. So the meal keeps its time, and a cooking is a task only when you tie one, in time the meal already keeps.
- A collection is a fact of your town, not a task of yours: it is an event, which every calendar program reads, and a holiday that moves it moves both gestures. Calm is the default, as a fine is a cost and not a person depending on you; the ring is there for who wants it.

#### Compared with other apps {#routines-compared}

As read on 23 December 2026, from each app's own pages unless said.

| | Sioul | Tody | Sweepy |
|---|---|---|---|
| One open turn, never a pile | ✓ | ✓ | ? |
| Counted from the last time done | ✓ | ✓ | ? |
| What an undone turn does, said per routine (waits, skipped, adds up) | ✓ | ✗ | ✗ |
| Late said as days or a colour | ✗ (never) | ✓ ("5 days overdue", red) | partly (indicators) |
| Streaks, points or a leaderboard | ✗ (never) | ✓ (leaderboard) | ✓ (points, streaks) |
| Time per turn, estimated when not timed | ✓ | ✗ | ✗ |

Sources: todyapp.com and sweepy.com (pages read, 23 December 2026).

### Sounds {#sounds}

The sound button in the status line plays, never by itself:

- **To focus**: white, pink or brown noise;
- **Nature, made here**: waves on a beach, rain, wind in the trees, crickets at night, a distant storm, birds at dawn; the waves, the wind, the storm and the birds tuned against real recordings. Noise and nature are made as they play: they never loop, each listen is new, and each sound drifts slowly over minutes;
- **Your recordings**: any sound in a `sounds` folder of your notes (Ogg, Opus, FLAC or WAV loop without a gap).

One at a time, looping without a seam, fading in and out over five seconds. Noise helped attention a little for people with ADHD traits, and cost a little for others (Nigg et al. 2024): it is offered, not pushed. Across studies, natural sounds lowered stress and improved mood (Buxton et al. 2021).

### The Tasks settings {#the-tasks-settings}

The ⚙ at the top of the page:

- **When offices are open**.
- **Kinds of task**: renamed, taken away or added; tasks keep the kind they have.
- **Categories**: renamed on every task that has them, or taken off them all.
- **Categories' icons and colours**: each category may show an icon before its name, and a colour if you want one (**Icon and colour…**, the same block as Mail's topics). Tasks and events share their categories, so a category looks the same in both; "Admin" and "admin" are one.
- **Task lists**: each list that holds only tasks, and under it where it comes from: your account and its server, Sioul's own on your devices, or an account no longer set up; and which extension puts its sets into it, if any. Yours is renamed here and on its server at the next sync, with Undo. **Remove…** opens a card that says how many tasks it holds and what its server keeps, and offers to move them first into another list of yours, or to remove them with it; a copy of the list is set aside before it goes, the way back, in Agenda ⚙ ▸ **Copies of removed agendas** ([Your agendas on their servers](agenda.md#agendas-on-their-servers)). A list kept in Sioul, on no server, goes from all your devices; one on this device only goes from here. A list someone else shares with you has **Stop showing…** instead, and one of an account you no longer have is removed from this device alone. **New task list…** makes one, on the account you choose, under the name you type. A calendar that also takes events is renamed and removed with the calendars, in Agenda ⚙ ▸ **Your agendas**, and is not listed here; and a list of tasks alone is not listed there. Each list's row also says whose it is, who sees it, what you may do with it, whether its tasks are **In your plan** and what it is for, as an agenda's does ([Several agendas](agenda.md#several-agendas)).
- **A task without an estimate counts** so many minutes: 30 unless you change it, from 5 to 240.
- **New tasks go into**: the list a new task's form starts on (another can be chosen there), and where new tasks from AI agents go. The list decides who can see a task, since a list can be shared.
- **What a new task is for**: *As the hours say, within its list* (unless you change it) or *As its list says* ([A new task](#a-new-task)).
- **Time blocks go into**: the calendar of the tasks you pin to a time; unless you choose one, the calendar new events go into ("Planned tasks" beside each task's list if you have one from before; for a list kept on this device only, a calendar of this device alone), else the time stays on the task itself. Sioul never makes one by itself.
- **An alarm in each block**: off unless you turn it on; five minutes before it, in the blocks made or moved from then on.
- **Folder of the days' pages**: where [the day's page](#the-day) keeps each written day, in your notes folder; « Journées » unless you change it.
- **Enter on the day's page**: *A line, as typed* (unless you change it) or *A task*.
- **A wait over ↗**: opens its row in [Settings ▸ Reminders](settings.md#reminders).
- **What a day holds** ([above](#what-a-day-holds)):
    - **Start from**: *As now*, *Lighter* or *Much lighter*;
    - **Days learned from**: 28 unless you change it, from 14 to 90;
    - **Even days**: off unless you turn it on;
    - **Time for you**: on unless you turn it off;
    - **How the plan follows changes**: *Adaptive* unless you change it, or *Steady* ([The plan](#the-plan)).
- **What is work** and **What is yours**: the categories that say what a task is for ([Hours](hours.md)).
- **Code**, last, only where Sioul's own GitHub connector (Sioul 0.1.0 and before) was on: "GitHub now comes as an extension.", with **Enable**, which brings the same tasks into the same list, with the token Sioul already keeps (if that sign-in fails, offline for instance, the extension's **Sign in…** uses that token again). Until then those tasks stay as they are and are no longer refreshed. GitHub's issues and pull requests now come through [its extension](settings.md#extensions), into a list you choose.

### A date asked and its hour {#a-date-asked-and-its-hour}

A date asked is a day, and it can have an hour: the field beside **Date asked** in the form. It says **No hour** until you give one, and that word is the button back. A date never gets an hour you did not give it. An empty **Can start from** or **Date asked** shows an example, 2026-10-05, is typed from its first place wherever you click, and opens its month on today ([A day and an hour](agenda.md#a-day-and-an-hour)).

- An hour means "done by". It holds no time and draws no block: "By 30 October, 16:00: three weeks left". The plan places the task before it, and the reminder says it.
- A task asked for today is placed today, before its hour, in the hours you have left, even when the day's budget is spent by its appointments: on its date the budget gives way, your hours do not. What your hours cannot hold stays on today's list, at no time, never moved to another day while today lasts. When the appointments alone fill the day, the day says so: "Today holds less: its events already count."
- When a date falls before the task's start, or at the very moment of it, the form says so and keeps nothing until you change one of them. A start and a date on one day stand: the day holds both.
- A list on Google Tasks keeps the day alone ("the time portion of the timestamp is discarded", its documentation says), so its form offers no hour.

### A task before an event {#a-task-before-an-event}

On a task's card, **+ ▸ Frees something else** opens one field: typed words find open tasks and events by their title, in every agenda, a person's too. On a new task, what you choose is tied once the task is made. Each row says its agenda. A repeating event comes by its next three times, each saying "Tue 10 Nov 11:00": a click ties the task to that time. So does an invitation to only some times of someone else's meeting.

- The task then reads "Before: Team meeting, Tue 10 Nov 11:00", and that time's card lists it under **To do before**, that time alone. Several tasks can come before one time.
- Its date asked becomes that time's start, and follows it if it moves. A date you give it yourself holds, and the tie stays.
- Only the task is written. The event's file stays as it is, so a meeting's guests hear nothing, and a calendar you only read can have tasks before its events.
- When that time has passed and the task is not done, the task stays open and reads "Was before: …". Nothing marks it, nothing counts it, and it never moves by itself. One button, **Next one: Thu 12 Nov**, moves it. A time cancelled, or gone since the series was timed otherwise, is said the same way: the task keeps its date, **Next one** is offered, and nothing is deleted.
- Tied to an event of one time, a task also takes that event's start as its date, its hour with it. A task tied before this keeps the date it has.
- A list on Google Tasks keeps no tie, so its form offers none.
- A task tied to one time of a series stays with that time until you move it.
- **From when, by when.** A tied task can say from when it can be done and by when, each from the event: "from 19:00 the day before, by its start", or "from its end, by 10:00 that day". Its start and its date asked are written from it, and move with the event. An AI agent you connect reads and writes it as `appointment_from` and `appointment_by`.
- **Each time.** For something to do before (or after) every time of a repeating event, such as the bins before each collection, make a rule on the Rules page: when an event of that agenda has a time within a week, call a template. Each time gets a task of its own, made from the template, tied to that time, with its window, done before it: several events the same day give several tasks. With **Each task lists its event's name as a box**, the event's name is a box of its task. Two devices make it once.

#### Why it works this way {#why-each-time}

A repeating task beside a repeating event would copy the event's rhythm and drift from it at the first holiday. A task of its own per time follows its own time, can get things of its own ("this time: …"), and is gone with that time, while the template keeps what is the same each time.

### Tasks given to others {#tasks-given-to-others}

On a list you share, a task assigned to other people and not to you is theirs: Sioul never puts it in your plan. It is never Now's step, never in The day nor in the agenda's day; its date asked is not in your agenda, and it asks for no reminder of it. A task that names you, or names you and someone else, is yours. A task that names nobody is yours in a list of your own, and nobody's in a list someone else shares with you: it stays out of your plan and your views, as theirs do. A step that names nobody belongs to whoever its bigger task is assigned to; a step that names you is yours, even in a task given to someone else, and it is planned for you.

List, Board and Gantt show your tasks. The person filter says whom, in a word or two: it starts on **Me**, your tasks alone. Its menu then lists each other person tasks are given to, with how many ("Alex · 20"), then **Nobody**, the tasks given to no one, then **Everyone but me**, the tasks given to others alone, then **Everyone**, every task, whoever it is assigned to. The last two are your choice, never set by themselves, kept until you change them, and while the filters are folded on a phone the page says which, so that others' tasks are never a surprise. One person shows every task assigned to them, theirs alone included. An AI agent you connect asks the same way (`assigned`: "me", the default, "nobody", "others", "anyone", or someone's address). Their tasks stay tasks like any other: you can open, change or finish them, and a task of yours that waits for one of them waits until it is done.

Sioul knows you by the cards and e-mail addresses on your own page, **Your details**, and by your accounts' addresses. When it knows neither, every task stays yours: nothing is left out on a guess.

### Not negotiable {#not-negotiable}

Some things must be done before a time, however the day goes: before leaving home at 8:10, the children dressed, the bags packed, the windows closed. The switch **Not negotiable**, in the pill of its date (where a date gives it its sense), keeps it on its date asked and before its hour. It does not become an appointment: nothing is written in your calendars, and its hour stays "done by".

- Give the task a date asked, with an hour when it must be done by one. Without a date, nothing holds it, and the switch says so.
- A list of things to do before leaving is a task with steps: the switch on the task holds every step, in their order.
- The plan keeps it on that day whatever the day holds: a full day, a hazy or foggy one, more heavy steps than the day takes, a day off. Its time is taken from that day, so the rest of the day gets lighter, and other steps go to later days when they must. Now says it once: "Before 08:10, what cannot wait comes first. To make room, the plan moved some of today's other steps to later days."
- The day lays its steps one after the other, the last ending at its hour, even before your hours begin. When something is in the way, a meal or an event, they go one after the other in the free time before it. Nothing of it is left out.
- On Now, its steps come first, in order, in fog too and before your hours begin, with the reason "It cannot wait: before 08:10." **Not now** still sets it aside when you choose.
- Before an appointment: a task you tie to an event ([A task before an event](#a-task-before-an-event)) is marked so by itself, and ends when you leave, its rides and walks counted. Untied, it can wait again. A task that a rule made from a message is never marked by itself: whoever writes to you does not decide what cannot wait. A mark you take off stays off, and one you set yourself stays on. The rules **What prepares an appointment cannot wait** and **A preparation untied can wait again** do it: turn them off in [Rules](rules.md) and only you set the mark.
- Once its hour has passed, the switch holds nothing more: the task, if it is not done, is an ordinary task again. Nothing marks it, nothing counts it.
- A list on Google Tasks keeps no such mark, so the switch is greyed there.
- An AI agent you connect reads and writes it as `non_negotiable`.

### Important, normal, can wait {#importance}

A task needs no date and no hour to come at its turn: one word is enough. Every task is **Normal** until you say that it is **Important**, or that it **can wait**. Choose it in its pill on the task's card, in the menu of its row (right click, or a long press on a touch screen), or for several tasks at once. **Undo**, on the status line, puts back what a row's menu changed.

- **Important** comes before the others, except what must start within two days to keep its date, or would miss it otherwise (Sioul looks three weeks ahead; for a further date, the task's card says when it would not be kept). Now says "It is important."
- **Can wait** comes after everything else that can be done now, even if you started it, or if its date has passed. Now offers it when nothing else can be done, and says so. Its card still shows its date.
- A task that something important waits for is as important. One that can wait never holds back one that cannot.
- What is [not negotiable](#not-negotiable), at a set time, or before an appointment keeps its place, whatever the word.
- A step takes the word of its bigger task, unless it has its own.
- On a row, a flag says important, a minus says that it can wait. A normal task has no mark.
- The word stays when the task comes back. It is the priority that other programs know (Nextcloud Tasks, Tasks.org): the number they wrote is kept until you choose another word.
- A list on Google Tasks keeps no importance, so the pill is greyed there.

### A task that comes back {#a-task-that-comes-back}

Watering the plants, the bins, the laundry: a task that comes back is one task with many turns. Ticked done, it comes back at its next turn, open again.

- **When you want.** Piano, ironing, a wash: a [routine](#routines) you do now and then, never on a schedule, made in the tab **Routines**. It rests out of your plan and your lists; **Plan…** in the tab, or its first letters in the new-task line (**Routine: …**), call it for today. Done, it rests again. Its card says how long it usually takes and the last time: "35 min usually, last time Saturday".
- **How often, and from when.** In the editor of its date, **Comes back** takes a number and a unit: every day, every 14 days, every 2 weeks, every month, every year; 0, it does not come back. Beside it, **Counted** says from when: **On fixed dates** (the bins on Tuesdays, the rent on the 5th) or **Since the last time** (the sheets, the sourdough: done two days late, the next turn comes 14 days after that). The pill of the date says it in words: "Every 14 days, since the last time".

- **On its day of the month.** A task asked for the 31st comes on the 28th in February, and on the 31st again in March: each turn is counted from the day the series began, never from the turn before. A task on 29 February comes on the 28th, and on the 29th again in a leap year. Change its dates or how it comes back, and the series starts again from the day you give.
- **Not done on its day**, the same turn waits; turns never pile up, and nothing is late.
- **Its list to tick and its steps open again** at each new turn: the bag packed last Monday starts with nothing ticked.
- **The time spent is this turn's**: "8 min today", never the sum of every turn, and a daily task timed once is planned at its full length the next day.
- **On a tight day**, when the day cannot hold everything, what gives way first is a turn you said can be skipped: it is not planned that day, still offered if you want it, and skipped once the day is over if you did not do it. Then a turn you said waits goes to the next day with room. A task with a long version takes its short one before its turn moves.
- **Not today**, on a task that comes back every day, skips this turn: the status line says so, with **Undo**, and it comes back tomorrow, its next turn. On a task that comes back less often, **Not today** puts it off until tomorrow, the turn waiting.
- **What waits for it waits for one turn.** Hanging the laundry waits for this day's washing, never for tomorrow's: once the washing is done, the laundry is free the same day. With the washing every two days and the folding every day, on a day without washing the folding waits for nothing. A task done once that waits for one that comes back is free once a turn is done after it was made. A wait "a week after" counts from the turn done, and its reminder comes then.
- **A turn skipped carries what waited for it.** **Not today** on the washing moves the laundry to its next turn too, and the folding after it. **Not today** on the laundry leaves the washing optional that day: still offered, never planned, unless something else waits for it or it cannot wait. Each is said on the status line with **Undo**, and the skip's own **Undo** puts them back with it. These are two rules you can turn off on the Rules page: **A turn skipped skips what waited for it** and **A turn skipped frees what it waited for**.
- **Given up for good**, a task holds what waits for it: that is no longer offered nor planned. Its card says what it waits for was given up ("Waits for: Run the washing machine, given up"), with two buttons under that wait: **Give up too**, and **No longer needs it**, which takes the wait away.
- **Not negotiable**: what a task that cannot wait waits for cannot wait either, that day.
- An AI agent you connect reads its last turn (`turn`), how often it comes back (`every`) and how its next turn is counted (`rhythm`), and reads and sets the day it is optional (`optional_on`).

### Elsewhere in Sioul {#elsewhere-in-sioul}

- **From the command line**: `sioul tasks` and `sioul focus` do what the page does ([below](#from-the-command-line)).

## Why it works this way {#why-it-works-this-way}

- One next step, small, with a when: "When X, I do Y" plans raise follow-through (Gollwitzer & Sheeran 2006). Too many options weigh most when choosing is hard (Chernev, Böckenholt & Goodman 2015).
- Nothing overdue: forgiving oneself for procrastinating lowered later procrastination (Wohl, Pychyl & Bennett 2010).
- Splitting a task makes it startable and its estimate truer (Kruger & Evans 2004).
- Time made visible, without a ticking clock: training with visual timers and day schedules helped children with ADHD manage time, tested together (Wennberg et al. 2018).
- A line for where you stopped frees the mind for the next thing (Leroy & Glomb 2018).
- In the background: two tasks disturb each other most when they draw on the same resource (Wickens 2008). Waiting for a build takes the mind, shining shoes takes the hands, so the load keeps the mind's costs of the task in the background and drops its body's. That this split matches how a day feels was not tested: a design choice of Sioul's, built on that finding.
- A call back said once, at a time you chose, held by do-not-disturb: interruptions cost even when ignored (Mark, Gudith & Klocke 2008), so it never becomes one more. Coming back to check by yourself is the cost it removes; that it removes it was not measured. Its line keeps where you stopped (Leroy & Glomb 2018).
- A day and an hour by keyboard alone or by pointer alone: no study compares ways of setting a time, so the panel is an inference, resting on what WCAG 2.2 asks ([finding 71](../dev/research.md)).
- Capacity is lower on some days, and only you know which (Raymaker et al. 2020; Chen, Meng & Nie 2026).
- The day's page: writing an intention down helps carry it out, and quick capture matters more than filing; most short notes are never searched for, yet their owners still understand them (Bernstein et al. 2008; Van Kleek et al. 2011). That a bullet journal helps people with ADHD or autistic people rests on testimony only: no study tested one. Tools that ask for upkeep get dropped and leave guilt (Liu et al. 2026), so the page asks for nothing: no prompt (writing on demand harms some people: Sbarra et al. 2013), no title, no type, nothing carried forward at midnight.
- A count that hides things is a wall: every "3 more" opens what it counts, and a task asked for today stays on today's list whatever the plan does with the rest. That a full list of the day weighs less than a hidden one when the day must be done was not tested: a design rule of Sioul's.
- "Done" asks nothing: it says the minutes it counts, measured or "about 20 min" from the estimate, and a press corrects them. Asking at every tick would be one more chore (Liu et al. 2026); an estimate is never billed.
- Closing work with a place for what remains helps leave it in the evening (Smit 2016), and a list for tomorrow written at bedtime helped people fall asleep sooner (Scullin et al. 2018). One answer a day on how it went is what a plan needs to learn what a day can hold, rather than what you usually do.

- A task before an event writes nothing into the event, because a server tells every guest of any change to a meeting (RFC 6638). No standard names one time of a repeating event in a tie (RFC 5545, RFC 9253), so the task carries it, on a line of Sioul's own, and writes its date out where every CalDAV program can read it. That no program loses that line, or what it does if it does, was not tested.
- A time passed moves nothing by itself: a task is about that meeting, and which one comes next is yours to say. This is a design rule of Sioul's, not a finding: no study of it turned up.
- A full view is for managing, so it hides nothing; only the calm tab, Now, follows your hours. A design rule of Sioul's too: fighting a page for the whole picture weighs more than seeing it.
- Not negotiable is an exception you make: by the switch, or by saying that a task comes before an appointment, whose hour does not wait. The plan judges a day by what you can do, and some things, a child's bag before school, cannot wait for a better day. Its time is taken from that day rather than added to it, so that the day stays as light as it can. A design rule of Sioul's, not a finding.
- A plan that moves by itself can be a load of its own, and a plan that never moves misleads: the W3C's guidance on cognitive accessibility asks for consistency and for control over when content changes (W3C 2021), so a steady plan is one choice away, and adaptive stays the default. Which one helps whom was not tested.

More in [what the research says](../dev/research.md), findings 6 to 23, 71, 72, 73 and 99, and in [What a day holds](../dev/capacity.md).

## Compared with other apps {#compared-with-other-apps}

As of October 2026, from each app's own documentation; the two rows on a task's steps, as of November.

✓ documented; **partly**, with a note; ✗ not found in the app's own documentation (for Sioul: not built); ? not confirmed; — not applicable. Sioul's column was checked against its code.

Things 3 and OmniFocus, which run on Apple's devices only (OmniFocus also on the web), are described in one sentence each under the first table. How other CalDAV programs treat waits between tasks is in [For technical readers](#waits-in-other-caldav-programs).

**Your tasks**

| | Sioul | Todoist | TickTick | Microsoft To Do | Tasks.org |
|---|---|---|---|---|---|
| One next step, with why it comes now | ✓ | ✗ | partly¹ | partly² | ✗ |
| Tasks that wait for others | ✓ | ✗³ | ✗ | ✗ | ✗⁴ |
| A day to start, apart from the date asked | ✓ | ✗⁵ | partly⁶ | ✗ | ✓ |
| Plans your day by itself | ✓ | ✗ | partly⁷ | ✗ | ✗ |
| A task in one typed line | ✓ | ✓ | ✓ | partly⁸ | partly⁹ |
| Board and timeline views | ✓ | partly¹⁰ | ✓¹¹ | ✗ | ✗ |
| A focus timer | ✓ | ✗¹² | ✓ | ✗ | partly¹³ |
| Nothing counted against you: no red overdue, no points | ✓ | ✗¹⁴ | ✗¹⁵ | ? | ✗¹⁶ |
| An end-of-day review | ✓ | ✗ | partly¹⁷ | ✗¹⁸ | ✗ |
| Reminders at a place | ✗ | ✓¹⁹ | ✓²⁰ | ✗²¹ | ✓ |
| Shared lists, tasks given to others | ✓²² | ✓ | ✓ | ✓ | partly²³ |
| Standard tasks on a server you choose (CalDAV); free software | ✓ | ✗ | ✗²⁴ | ✗²⁵ | ✓ |
| Tasks encrypted end to end when they sync | partly²⁶ | ✗²⁷ | ✗²⁷ | ? | partly²⁸ |
| Steps inside a task | ✓²⁹ | ✓³⁰ | ✓³¹ | ✓³² | ✓³³ |
| A task shows its next step, not all its steps | ✓³⁴ | ✗³⁵ | ?³⁶ | ✗³⁷ | ?³⁸ |

1. "Suggested Tasks" sorts tasks into four groups to pick from: recently added, postponed, long overdue, upcoming.
2. My Day's suggestions, to pick from; whether a reason is shown is not confirmed.
3. Only through a third-party add-on listed in its directory.
4. Requested on its tracker since 2020.
5. "Todoist does not support start dates that hide your tasks until their start date is due."
6. A task can have a start and an end time (Premium); it is not hidden until then.
7. Its AI assistant can place tasks in your free time when you ask, and changes nothing until you confirm (Premium).
8. Hashtags become tags; dates typed in the title are not confirmed.
9. Tags, priority and simple dates, from its own code; fuller parsing is an open request.
10. A board, and a calendar on the Pro plan; no timeline.
11. The Timeline is a Premium view.
12. Its own page points to other apps for a timer.
13. A timer per task that notes the time spent; no Pomodoro.
14. Overdue dates in red; Karma points are lost for tasks five days overdue (Karma can be turned off).
15. An "Overdue" group; achievement points can be lost when tasks are delayed.
16. An "Overdue" filter; overdue dates in the error colour (from its own code).
17. A daily reminder to review and plan, and a "Summary" of what got done.
18. My Day empties at midnight; there is no review.
19. On the Pro plan, on phones.
20. On phones (its help says iOS and Android; its feature page says iOS only).
21. Requested on Microsoft's own forum since 2019.
22. A list shared on your CalDAV server, its tasks assigned to people by their contact cards, with no invitation sent; a task assigned to others alone stays out of your plan ([Tasks given to others](#tasks-given-to-others)). A child's tasks, each taken by you or by the other parent, whom Sioul asks ([Agenda, Children's events](agenda.md#childrens-events)).
23. Shared lists through its cloud, or a Nextcloud, ownCloud or sabre/dav server; no assigning.
24. It can show CalDAV calendars; its own tasks are not offered over CalDAV.
25. Tasks live in Exchange Online.
26. A list kept on this device travels sealed between your devices; a list on your CalDAV server is stored there as the standard has it, sent over an encrypted connection but readable by whoever runs the server.
27. Encrypted in transit and at rest on the company's servers; end-to-end encryption is not in its security pages.
28. With EteSync only.
29. Sioul: steps in an order of your own; a step can be broken down into steps of its own.
30. Todoist: sub-tasks, in four indent levels.
31. TickTick: subtasks, in five levels, each with what a task has; simple check items in the description too (its post of December 2020).
32. Microsoft To Do: Steps inside a to-do (its post of June 2018).
33. Tasks.org: "infinite-depth subtasks".
34. Sioul: a task with steps is one row, "next: Brush teeth", and its arrow shows the rest. Folded, the row counts nothing; opened, it says how many steps are left.
35. Todoist: a count of sub-tasks, which opens them all.
36. TickTick: its help page on multilevel tasks could not be read; a search summary of it says progress is computed from check items.
37. Microsoft To Do: under the name, how many steps there are and how many are done (its post of June 2018).
38. Tasks.org: its own site names subtasks only.

Things 3 keeps a start date apart from the deadline and has no points, and no dependencies: its own tip for a blocked to-do is a "Waiting" tag. OmniFocus has sequential projects, where only the first action is available and the next ones wait, defer and planned dates apart from due dates, and sync encrypted end to end; overdue items show in red.

Things 3 has checklists inside a to-do, and headings inside a project. Apple Reminders lets every reminder have subtasks, with iCloud Reminders. Google Tasks allows up to 2,000 subtasks per task; a repeating task can have none. Nextcloud Tasks supports subtasks. None of these pages describes a task showing its next step in place of the rest.

**Planning your day**

| | Sioul | Motion | Reclaim.ai | Sunsama | Tiimo |
|---|---|---|---|---|---|
| Places your tasks in the day by itself, around your events | ✓ | ✓ | partly¹ | partly² | ✗³ |
| Plans again by itself when something changes | ✓ | ✓ | ✓ | partly⁴ | ✗⁵ |
| Hours for each kind of work (work, personal…) | ✓ | ✓ | ✓ | ✓ | ✗ |
| Room kept for meals, breaks and rest | ✓⁶ | partly⁷ | ✓⁸ | partly⁹ | ✗ |
| Tasks that wait for others | ✓ | ✓ | ✗ | ✗ | ✗ |
| One next step, with why it comes now | ✓ | partly¹⁰ | partly¹¹ | ✗ | partly¹² |
| A lighter plan on a hard day | ✓¹³ | ? | partly¹⁴ | partly¹⁵ | partly¹⁶ |
| Learns how long your tasks really take | ✓ | ✗ | ✗ | ✓ | ✗ |
| An end-of-day review | ✓ | ✗ | partly¹⁷ | ✓ | partly¹⁸ |
| Missed dates and undone tasks never counted or shown in red | ✓ | ✗¹⁹ | ? | ✗²⁰ | ✗²¹ |
| A visual timer; routines played step by step | ✓ | ✗ | ✗ | partly²² | ✓ |
| Free software; your data on your own devices and servers (CalDAV) | ✓ | ✗²³ | ✗²³ | ✗²³ | ✗²³ |

1. Reclaim 1.0 places tasks. Reclaim 2.0, the default for new accounts since May 2026, recommends tasks and places only focus, habit and buffer blocks.
2. On request, for one task or many, inside your schedules and around your events.
3. Its Co-planner suggests times that you save; full automatic planning was left out by design.
4. Only its own task blocks, when they overlap or end early; meetings never move.
5. When you ask the Co-planner.
6. Your meals, naps and night, a pause after each step, a quarter of an hour after a heavy one, and two slots of time for you.
7. "A 15-minute break every 2 hours" and travel time; lunch as a fixed event.
8. A lunch habit inside a window, breaks between tasks, decompression after meetings, travel buffers.
9. A gap before each planned task and break reminders; no rule for lunch or travel.
10. Its agenda shows what is next; reasons are given only for tasks it could not place.
11. Reclaim 2.0 suggests three to five "Relevant Now" tasks, without a reason for each.
12. Its Co-planner suggests one task to do now.
13. You say how the day is (clear, haze or fog), and what a day holds is learned from how your evenings say the days went.
14. You can ask its assistant for something lighter.
15. A daily workload limit in hours, with warnings.
16. Its Co-planner asks about your energy; a mood log on iOS.
17. A nightly calendar review and a morning digest (2.0); a weekly report.
18. A "Review today" check-in, where you choose what to move and can log your mood.
19. A red "Past Due".
20. Tasks roll over at midnight with a counter of the days they rolled over.
21. Streaks and trophies, on iOS.
22. A task timer, a focus mode and a Pomodoro view; no step-by-step routines.
23. Google, Outlook or iCloud calendars, no CalDAV; your data in the company's cloud; a proprietary service.

Others do more in places: reminders at a place (Todoist, TickTick, Tasks.org); tasks encrypted end to end on their way between devices (Tasks.org with EteSync, OmniFocus); Reclaim.ai's protected lunch and travel time in shared calendars; Sunsama's workload limit in hours; Tiimo's visual timers on every step; apps on every platform and many integrations (Todoist). Sioul also warns once when a date asked will not hold, as Motion and Reclaim 2.0 do: the row on red and counting is about colour and counting, not about that warning.

??? info "Sources"
    Read on 8 October 2026, but for the steps' sources, marked.

    - **Todoist, sub-tasks**, read 6 November 2026: <https://www.todoist.com/help/articles/introduction-to-sub-tasks-kMamDo>
    - **TickTick, its review of 2020**, read 6 November 2026: <https://blog.ticktick.com/2020/12/18/ticktick-feature-review-2020/>
    - **TickTick, multilevel tasks (a search summary)**, read 6 November 2026: <https://help.ticktick.com/articles/7055782219767349248>
    - **Microsoft To Do, Steps (2018)**, read 6 November 2026: <https://techcommunity.microsoft.com/blog/to-doblog/introducing-list-sharing-and-steps-in-microsoft-to-do/200109>
    - **Tasks.org**, read 6 November 2026: <https://tasks.org/>
    - **Things 3, its features and guide**, read 6 November 2026: <https://culturedcode.com/things/features/>, <https://culturedcode.com/things/guide/>
    - **Apple Reminders, subtasks**, read 6 November 2026: <https://support.apple.com/en-us/102484>
    - **Google Tasks, subtasks**, read 6 November 2026: <https://support.google.com/tasks/answer/7675772?hl=en>, <https://developers.google.com/workspace/tasks/reference/rest/v1/tasks/move>
    - **Nextcloud Tasks**, read 6 November 2026: <https://github.com/nextcloud/tasks>
    - **Todoist**, help centre articles on start dates, dates and times, Karma, time blocking, quick add, the board layout and location reminders, its Pomodoro page, the Ganttify add-on's listing and its plans: <https://www.todoist.com/help/articles/does-todoist-support-start-dates-qhqlgZhk>, <https://www.todoist.com/help/articles/introduction-to-dates-and-time-q7VobO>, <https://www.todoist.com/help/todoist/features/introduction-to-karma-OgWkWy>, <https://todoist.com/help/articles/time-blocking-in-todoist-d6Pf1uTpc>, <https://www.todoist.com/help/articles/use-task-quick-add-in-todoist-va4Lhpzz>, <https://www.todoist.com/help/articles/use-the-board-layout-in-todoist-AiAVsyEI>, <https://www.todoist.com/productivity-methods/pomodoro-technique>, <https://www.todoist.com/help/articles/use-location-reminders-in-todoist-uGcwH2AJ6>, <https://www.todoist.com/integrations/apps/ganttify>, <https://www.todoist.com/help/account-and-billing/plans/todoist-plans-pricing-and-billing-faq-Vq2z0HWL6>
    - **TickTick**, its help centre (all 96 articles searched) and its upgrade page: <https://help.ticktick.com/articles/7401564165023727616>, <https://help.ticktick.com/articles/7055782010496745472>, <https://help.ticktick.com/articles/7503016104470511616>, <https://help.ticktick.com/articles/7055782381696843776>, <https://help.ticktick.com/articles/7082302534169133056>, <https://help.ticktick.com/articles/7056594711640801280>, <https://help.ticktick.com/articles/7055782395743567872>, <https://help.ticktick.com/articles/7209388126463066112>, <https://ticktick.com/upgrade>
    - **Microsoft To Do**, Microsoft's support pages on My Day, To Do in Outlook, dragging a task to the calendar, assigning in shared lists, and the request for location reminders on Microsoft's own forum: <https://support.microsoft.com/en-us/todo/my-day-and-suggestions>, <https://support.microsoft.com/en-us/outlook/calendar/manage-tasks-with-to-do-in-outlook>, <https://support.microsoft.com/en-us/outlook/calendar/drag-a-task-to-your-calendar-with-to-do-in-outlook>, <https://support.microsoft.com/en-us/todo/assign-tasks-in-shared-lists>, <https://support.microsoft.com/en-us/todo/welcome-to-microsoft-to-do>, <https://techcommunity.microsoft.com/discussions/to-doinsiders_android/feature-request-location-based-reminders/401454>
    - **Tasks.org**, its documentation on sync and places, its prices, its post on shared lists, its tracker and its source code: <https://tasks.org/docs/sync>, <https://tasks.org/docs/location>, <https://tasks.org/pricing>, <https://tasks.org/blog/shared-lists-are-coming>, <https://github.com/tasks/tasks/issues/1202>, <https://github.com/tasks/tasks>
    - **Things 3**, Cultured Code's support articles: <https://culturedcode.com/things/support/articles/2803579/>, <https://culturedcode.com/things/support/articles/2237050/>
    - **OmniFocus**, the OmniFocus 4 Reference Manual 4.9.3 ("Project Type", "Dates and Times", "Encrypted Sync", "Overdue"): <https://support.omnigroup.com/documentation/omnifocus/universal/4.9.3/en/print>
    - **Motion**, its whole help centre (176 pages, from its index), with how auto-scheduling works, project stages and blockers, task states, and its prices and downloads: <https://www.usemotion.com/help/llms.txt>, <https://www.usemotion.com/help/time-management/auto-scheduling/reference-auto-scheduling/how-auto-scheduling-works-behind-the-scenes>, <https://www.usemotion.com/help/project-management/projects/reference-projects/project-stages-and-blockers>, <https://www.usemotion.com/help/project-management/task/reference-tasks/task-states-and-task-types>, <https://www.usemotion.com/pricing>, <https://www.usemotion.com/download>
    - **Reclaim.ai**, its whole help centre (223 articles, from its index), with the 2.0 tasks overview, hours and buffer time, and its prices: <https://help.reclaim.ai/llms.txt>, <https://help.reclaim.ai/en/articles/16558552-reclaim-2-0-tasks-overview>, <https://help.reclaim.ai/en/articles/3600766-set-your-working-meeting-personal-custom-hours>, <https://help.reclaim.ai/en/articles/4281992-buffer-time-overview-travel-decompression-and-tasks-habit-breaks>, <https://reclaim.ai/pricing>
    - **Sunsama**, its user manual (105 pages), with timeboxing, daily planning, planned and actual times, task rollover, and its prices: <https://help.sunsama.com/>, <https://help.sunsama.com/docs/usage-guides/timeboxing/timeboxing-auto-scheduling>, <https://help.sunsama.com/docs/usage-guides/daily-planning>, <https://help.sunsama.com/docs/usage-guides/tasks/planned-and-actual-times>, <https://help.sunsama.com/docs/getting-started/basics/task-rollover-and-recurring-tasks-the-basics>, <https://www.sunsama.com/pricing>
    - **Tiimo**, its FAQ and feature guides, its article on the Co-planner's design, and its streaks page: <https://www.tiimoapp.com/faq>, <https://www.tiimoapp.com/resource-hub/ai-co-planner-design>, <https://www.tiimoapp.com/faq/focus-timer>, <https://www.tiimoapp.com/product/streaks>

**An hour on a date asked**

As of November 2026, from each maker's own pages; "summary" means a search summary of that page, not the page read.

| | An hour on the date | What it does |
|---|---|---|
| Sioul | a day by default, an hour when you give one | "done by": the plan places the task before it; a day alone never gets an hour |
| [Google Tasks](https://developers.google.com/workspace/tasks/reference/rest/v1/tasks) | none: "the time portion of the timestamp is discarded" | `due` is the day to do it, and "doesn't represent the deadline of the task" |
| [Apple Reminders](https://support.apple.com/en-us/102484) (summary) | a date, or a date and time | a date without a time notifies at 9:00 by default |
| [Todoist](https://www.todoist.com/help/articles/introduction-to-reminders-9PezfU) (summary) | a date, or a date and time | a time can add an automatic reminder, with lead time in settings |
| [Things](https://culturedcode.com/things/support/articles/2803579/) (summary) | a start date and a deadline are separate, a reminder is a separate time | a deadline task stays active; a start date brings it forward |
| [Microsoft To Do](https://support.microsoft.com/en-us/todo/add-due-dates-and-reminders-in-microsoft-to-do) (summary) | a due date, and a separate "Remind me" date and time | |
| [Reclaim](https://help.reclaim.ai/en/articles/12304458-carve-out-time-for-work-with-tasks) (summary) | a due date means finish before that date | it carves out blocks before it |
| [Morgen](https://www.morgen.so/guides/the-starter-guide-to-morgen-tasks) (summary) | a scheduled block can sit before the due date | [a recurring due date](https://www.morgen.so/guides/recurring-due-dates) makes a new instance when done |

**A task tied to an event**

| | The tie | A repeating event |
|---|---|---|
| Sioul | the task carries the tie and its date; the event is never written | one time of it, which survives being moved; passed, the task stays open, and one button moves it |
| [Akiflow](https://product.akiflow.com/p/assign-todos-to-meetings) | users ask for it on its board, with no status shown | the request asks for one occurrence or the series; a slot at the event's time "doesn't move when the event does" |
| [Google Tasks' API](https://developers.google.com/workspace/tasks/reference/rest/v1/tasks) | no field links a task to an event | not applicable |
| [Pinwork](https://pinwork.app/articles/add-task-to-apple-calendar-while-creating-it/) (summary) | a repeating task writes an event for its current occurrence and keeps the rule on the task | the opposite direction, with the same one-at-a-time idea |
| [RFC 5545](https://icalendar.org/iCalendar-RFC-5545/3-8-4-5-related-to.html) | RELATED-TO names a UID | [RECURRENCE-ID](https://icalendar.org/iCalendar-RFC-5545/3-8-4-4-recurrence-id.html) addresses one instance, and RELATED-TO has no way to use it |
| [RFC 9253](https://www.rfc-editor.org/rfc/rfc9253.html) | adds FINISHTOSTART and others, GAP, and LINK | it does not mention RECURRENCE-ID |

## For technical readers {#for-technical-readers}

### In the standards {#in-the-standards}

Each task is a `VTODO` (RFC 5545 §3.6.2) in a CalDAV task list, one file each, changed line by line, so that what another program wrote comes back exactly and a form saved unchanged writes nothing.

| What | Written as |
|---|---|
| A step of a bigger task | `RELATED-TO;RELTYPE=PARENT:<UID>`, in the step |
| Its place among the steps | `X-APPLE-SORT-ORDER`, as Nextcloud Tasks, Tasks.org and Apple Reminders write it |
| A list to tick | lines of a GitHub task list in its notes (`DESCRIPTION`): `- [ ]`, `- [x]`, and `- [-]` for not needed this time |
| Waits for another task | `X-SIOUL-RELATED-TO;RELTYPE=DEPENDS-ON:<UID>` (RFC 9253 §5's type), in the task that waits |
| Waits, with a gap ("the answer comes within two weeks") | `X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:<UID>`, in the task that comes first (RFC 9253 §4). Written by `sioul tasks import`, and by the form's **Then wait**; in months, `GAP=P62D;X-SIOUL-GAP-MONTHS=2` (31 days a month for programs that know no months: never less); its longest time and what happens at its end beside it, `X-SIOUL-GAP-MAX=PT45M;X-SIOUL-GAP-END=RING` (a program that does not know them reads the least time alone). Read from any program in RFC 9253's own form too (`RELATED-TO`), `NEXT` too |
| Can start from; the date asked | `DTSTART` (kept in `X-SIOUL-START` too where Android's account managers would drop it: the same day as its date asked); `DUE` |
| How long it takes | `ESTIMATED-DURATION` (draft-ietf-calext-ical-tasks) |
| Its kind; "needs an open office" | `X-SIOUL-CONCEPT;VALUE=URI` with a tag URI (RFC 9253 §8.1's `CONCEPT`, RFC 4151) |
| Its project | `X-SIOUL-REFID` (RFC 9253 §8.3's `REFID`) |
| Its notes, the mail it came from, its drafts, an event | `X-SIOUL-LINK` (RFC 9253's `LINK`) with `LINKREL` `describedby`, `via` or `related`; a message as `mid:` (RFC 2392) |
| Whom it is assigned to | `ATTENDEE;CN=<name>;DIR="urn:uuid:<the card's UID>";SCHEDULE-AGENT=CLIENT:mailto:<address>`, one line a person, with no `ORGANIZER`: no server sends an invitation (RFC 6638), and other programs that show a task's people (Thunderbird, jtx Board) show them. Such a task is never a meeting with others in Sioul: you and your agents change it as any task |
| The people and offices involved | `CONTACT;ALTREP="urn:uuid:<the card's UID>"`, the standard form of a card's address (an RFC 9562 URN), which other calendar programs keep and send back; `sioul:contact/<UID>`, as tasks were written before 26 November 2026, read too |
| Costs, gain, felt ratings, first estimate, time before and after, area, office hours, billed | `X-SIOUL-COST`, `X-SIOUL-GAIN`, `X-SIOUL-FELT-COST`, `X-SIOUL-FELT-GAIN`, `X-SIOUL-ESTIMATE-FIRST`, `X-SIOUL-BEFORE`, `X-SIOUL-AFTER`, `X-SIOUL-AREA`, `X-SIOUL-OFFICE-HOURS`, `X-SIOUL-BILLABLE` |
| Pinned to a time | a `VEVENT` in a calendar, tied both ways: `X-SIOUL-LINK` with a tag-URI relation (`X-SIOUL-REL`) in each, and `X-SIOUL-TASK` in the event |

RFC 9253's links, kinds, projects and waits are written under Sioul's own names since 27 October 2026 (`X-SIOUL-…`, with the same parameters): the account manager of Murena's phones crashes uploading the standard ones, and turns waits into subtasks ([Works with](compatibility.md#other-apps-on-the-same-accounts)). Sioul reads both forms, and rewrote once, in its own, the tasks and events your CalDAV accounts sync.

Taking a wait away in Sioul also takes away a `FINISHTOSTART` or `NEXT` that another program wrote for the same pair in the other task.

New lists are made with `MKCALENDAR` (RFC 4791 §5.3.1) and renamed with `PROPPATCH`. Google Tasks goes through Google's REST API, since Google serves no tasks over CalDAV.

### Waits in other CalDAV programs {#waits-in-other-caldav-programs}

RFC 9253 (August 2022) added `DEPENDS-ON` and four temporal relation types (`FINISHTOSTART` and its kin, with an optional `GAP`) to iCalendar's `RELATED-TO`, and three new properties: `LINK`, `CONCEPT` and `REFID`. Few task programs use them yet. cfait, free software for the terminal, the desktop and Android, has written `DEPENDS-ON` since November 2025. None of the seventeen established CalDAV task apps checked has waits between tasks, and requests have stayed open for years: Thunderbird's since 2003, Nextcloud Tasks' since 2017, Tasks.org's since 2020. What was found only in Sioul, among the projects searched, is the combination: `DEPENDS-ON` and `FINISHTOSTART` with `GAP`, each in the direction RFC 9253 gives it; `LINK`, `CONCEPT` and `REFID`; and a planner that schedules around waits. Since 27 October 2026 Sioul writes them under its own names, so that Android's account managers can send them back (above), and reads RFC 9253's own lines from other programs.

As of October 2026, from each program's own code and issue tracker, not tried with Sioul:

| Program | Platforms | Steps (subtasks) | Waits between tasks |
|---|---|---|---|
| Sioul | Linux, Windows, macOS, Android | ✓ | ✓ |
| cfait | Linux, FreeBSD, Windows, macOS, Android | ✓ | ✓¹ |
| Tasks.org | Android | ✓ | ✗² |
| Nextcloud Tasks | web (in Nextcloud) | ✓ | ✗³ |
| jtx Board | Android | ✓ | ✗ |
| OpenTasks | Android | partly⁴ | ✗ |
| Thunderbird | Linux, Windows, macOS | ✗⁵ | ✗⁵ |
| KOrganizer, Merkuro | Linux | ✓ | ✗⁶ |
| Errands | Linux | ✓ | ✗⁷ |
| Vikunja | web | ✓ | partly⁸ |
| Apple Reminders | iOS, iPadOS, macOS | ?⁹ | ✗ |

1. `DEPENDS-ON`, in the task that waits, as Sioul wrote it until 27 October 2026, since version 0.1.7 (November 2025): Sioul reads a wait made in cfait; one made in Sioul, under Sioul's own name since then, is no wait for cfait.
2. Requested since 2020. Through DAVx⁵, an RFC 9253 relation type has been rewritten as a parent (reported in 2023).
3. Requested since 2017, and `DEPENDS-ON` by name since June 2026.
4. In its storage, not in its screens; DAVx⁵'s FAQ says it no longer seems developed.
5. Subtasks and dependencies requested since 2003. Thunderbird keeps a relation it does not show as it is.
6. A wish for dependencies was declined as out of scope in 2004. KCalendarCore, beneath both, reads every `RELATED-TO` as the parent.
7. Reads every `RELATED-TO` as the parent, and writes one plain line back when it saves the task.
8. Blocking and preceding relations inside Vikunja; over CalDAV it writes only parent and child, and reads any other type as a parent.
9. Subtasks in iCloud; how they travel over CalDAV is not documented.

Also checked, with steps at most and no waits: GNOME Evolution, GNOME Endeavour, Planify, Chiri, 2Do (its "dependencies" are task titles written in a note), Fantastical, todoman and org-caldav. Two small, recent tools also carry dependencies over CalDAV: caldawarrior, a bridge for Taskwarrior (`DEPENDS-ON`), and tasknotes-caldav, a plugin for Obsidian's TaskNotes, which writes the temporal types with `GAP` in the task that waits, the other way round from RFC 9253: Sioul would read such a wait backwards.

**What other programs do with a wait.** RFC 5545 (§3.2.15) tells a program that does not know a relation type to read it as `PARENT`, which is why most apps show a wait as a subtask. KCalendarCore (under KOrganizer and Merkuro) and Errands read every `RELATED-TO` as the parent. DAVx⁵, the usual bridge on Android, rewrites RFC 9253's types as `PARENT` (for OpenTasks and Tasks.org) or drops them (for jtx Board) when it uploads a task. So a wait in RFC 9253's own form can turn into a subtask, or disappear, once another app saves that task. Sioul's own form since 27 October 2026 (`X-SIOUL-RELATED-TO`) is kept by DAVx⁵ as it is, and read by no other app ([Works with](compatibility.md#other-apps-on-the-same-accounts)). Google serves no tasks over CalDAV at all.

??? info "Sources"
    All read on 8 October 2026, in each program's own repository, documentation or tracker.

    - **RFC 9253**, "Support for iCalendar Relationships" (August 2022), §4, §5, §6.2, §8: <https://www.rfc-editor.org/rfc/rfc9253.txt>
    - **RFC 5545**, §3.2.15 (`RELTYPE`): <https://www.rfc-editor.org/rfc/rfc5545.txt>
    - **cfait**, its specification, `src/model/adapter.rs` and its changelog (0.1.7), and its F-Droid page: <https://github.com/trougnouf/cfait>, <https://f-droid.org/packages/com.trougnouf.cfait/>
    - **Tasks.org**, its sync documentation, `iCalendar.kt`, and issues 1202 and 2527: <https://tasks.org/docs/sync/>, <https://github.com/tasks/tasks>, <https://github.com/tasks/tasks/issues/1202>, <https://github.com/tasks/tasks/issues/2527>
    - **Nextcloud Tasks**, `src/models/task.js`, and issues 131 and 3188: <https://github.com/nextcloud/tasks>, <https://github.com/nextcloud/tasks/issues/131>, <https://github.com/nextcloud/tasks/issues/3188>
    - **jtx Board**, `Relatedto.kt` and its contract: <https://github.com/TechbeeAT/jtxBoard>
    - **OpenTasks**, its task contract, and DAVx⁵'s FAQ on tasks: <https://github.com/dmfs/opentasks>, <https://davx5.com/faq/tasks/advanced-task-features>
    - **DAVx⁵**, its synctools mapping of relations (`RelationsBuilder.kt`, `RelationsHandler.kt`, `RelatedToHandler.kt`): <https://github.com/bitfireAT/davx5-ose>
    - **Thunderbird**, `CalRelation.sys.mjs` and bug 194863: <https://github.com/thunderbird/thunderbird-desktop>, <https://bugzilla.mozilla.org/show_bug.cgi?id=194863>
    - **KOrganizer, Merkuro and KCalendarCore**, `incidence.h`, `icalformat_p.cpp`, `incidencewrapper.cpp`, and KDE bug 37011: <https://invent.kde.org/frameworks/kcalendarcore>, <https://github.com/KDE/korganizer>, <https://github.com/KDE/merkuro>, <https://bugs.kde.org/show_bug.cgi?id=37011>
    - **Errands**, `errands/lib/data.py`: <https://github.com/mrvladus/Errands>
    - **Vikunja**, its pages on task relations and CalDAV, and `pkg/caldav/caldav.go`: <https://vikunja.io/help/task-relations/>, <https://vikunja.io/help/caldav/>, <https://github.com/go-vikunja/vikunja>
    - **Apple Reminders**, its user guide: <https://support.apple.com/guide/reminders/welcome/mac>
    - **GNOME Evolution**, `e-cal-model.c` and issue 838: <https://github.com/GNOME/evolution>, <https://gitlab.gnome.org/GNOME/evolution/-/issues/838>
    - **GNOME Endeavour**, its sources and issues 347 and 488: <https://gitlab.gnome.org/World/Endeavour>
    - **Planify**, `core/Objects/Item.vala`: <https://github.com/alainm23/planify>
    - **Chiri**, `src/lib/ical/vtodo.ts`: <https://github.com/chiriapp/chiri>
    - **2Do**, its pages on CalDAV sync and task links: <https://www.2doapp.com/docs/macos/sync-with-caldav>, <https://www.2doapp.com/docs/macos/task-links>
    - **Fantastical**, its help: <https://flexibits.com/fantastical/help>
    - **todoman**, `todoman/model.py` and issue 568: <https://github.com/pimutils/todoman>, <https://github.com/pimutils/todoman/issues/568>
    - **org-caldav**, `org-caldav.el`: <https://github.com/dengste/org-caldav>
    - **caldawarrior**, its README: <https://github.com/alexandrebarsacq/caldawarrior>
    - **tasknotes-caldav**, `src/caldav/vtodoRelations.ts`: <https://codeberg.org/schobernoise/tasknotes-caldav>
    - **Google Calendar**, its CalDAV guide ("Doesn't support VTODO or VJOURNAL data"): <https://developers.google.com/workspace/calendar/caldav/v2/guide>

### How the plan is made {#how-the-plan-is-made}

- **Order**: Kahn's topological sort over the open tasks; loops found as strongly connected components (Tarjan 1972) and said, calmly. Tasks tied by waits or by being steps of one task form a stream (union-find): **Not now** sets a whole stream aside for the day.
- **The next step**, among the tasks free to start: the one started; then the one whose latest start (its date asked, minus the work behind it) has come, comes within two days, or would be missed otherwise; then the more important (`PRIORITY`: 1 to 4 important, 5 or none normal, 6 to 9 can wait); then the one whose latest start comes first; then the one that frees the most; then the smaller. What can wait comes after the others, started or not. A task is at least as important as what waits for it.
- **The days**: each task goes into the first day with room in the hours of its kind, after what it waits for (and its gap); events, meals, naps and the night are taken out first, with five minutes around each event and after each step. Each day is filled to 85 % of what it holds, cost by cost and in total; haze keeps 60 % of today's room, fog 30 %.
- **Lengths**: each task is laid at its corrected length ([How long things take](time.md#how-long-things-take)); each day keeps as free time the 85th percentile of a seeded simulation of its steps (one effect shared by the day, one per step), at most a third of the day. The simulation is seeded by the date and the tasks, so every device lays the same day.
- **What a day holds** is replayed from your days each time, never stored: the same record gives the same plan on every device. Its rules, and which numbers are guesses: [What a day holds](../dev/capacity.md).
- The plan is made again at start, every twelve hours, at midnight, and at once after any change it depends on, off the window's thread.
- **A steady plan** (`[planning] pace = "steady"`): the first plan of the day keeps the tasks it lays today, in its order (`kept` in `today.toml`, which travels with the rest of today); later plans rank them first in that order, after a task whose latest start is today, then the others as usual. **Plan again** forgets it, and the next plan keeps its own.

### Security, precisely {#security-precisely}

- CalDAV only over HTTPS: an `http://` address is refused. TLS through rustls, with your system's root certificates.
- Passwords in the system keyring: the Secret Service (KWallet, GNOME Keyring) on Linux, the Keychain on macOS, the Credential Manager on Windows, Android's KeyStore.
- Google: OAuth 2.0 for native apps (RFC 8252) with PKCE (RFC 7636, S256), through a loopback address on a random port; the refresh token in the keyring, the access token in memory only.
- Sharing between your devices: each record sealed with XChaCha20-Poly1305 (a random 24-byte nonce each, bound to its place), under a key made from your passphrase with Argon2id (64 MiB, 3 passes) and kept in each device's keyring. The **Time** part carries the time records, the session running, the day's reviews, the day's weather and where you stopped; **Lists kept here** carries the task lists kept on this device ([Sharing](sharing.md#what-it-protects-and-what-it-cannot-hide)).
- Files, on Linux: the reviews in `~/.local/share/sioul/reviews/`, the time in `~/.local/share/sioul/time/`, plain TOML; the system's own data folders elsewhere.
- GitHub, through its extension: its REST API, read only, with a fine-grained token kept in the extension's keyring entry; issues come into a list you choose; a task you already have there with the issue's link is marked as the extension's rather than made again.

### From the command line {#from-the-command-line}

```
sioul tasks [now]                      the next step, why, and the one after it
sioul tasks list [--by project|list] [--done] [words]
sioul tasks search [words] [--which both|tasks|events] [--project <id>] [--from <day>] [--to <day>]
sioul tasks board | timeline [--project <id>] | show <task>
sioul tasks add "Call the tax office tomorrow ~15m #taxes" [--list <account/id>] [--parent <task>] [--after <task>] [--no-sync]
sioul tasks move <step> [--before <step>] | parent <task> <bigger|none> | attach <task> <event|none> [--on <day or time>]
sioul tasks done | start | not-now | not-today | again <task>
sioul tasks weather clear|haze|fog
sioul tasks lists | new-list <account|local> <name> [--events] [--color <colour>]
sioul tasks import <file.toml> [--dry-run] [--no-sync]
sioul focus start <task> [--minutes 25] | status | stop [--done] [--note "…"]
sioul focus background [<task>] [--minutes <n>] [--note "…"] | back <task> | more <task> [--minutes 10]
sioul focus ask <task> "<words>" [--by <name>] | leave <task>
```

A task is named by its UID or the start of its title. `sioul tasks import` takes a plan written as a TOML file, waits with a gap included: [its format](../dev/tasks.md#importing).
