---
description: Sioul for people with ADHD - empty your head to an AI agent, which writes it into Sioul as tasks, appointments, steps of a few minutes and lists to tick; then one next step with its reason, the day laid out and time you can see. What it is not (a treatment), the exact words to say, a day lived with it, and what Sioul will not do.
---

# Sioul for people with ADHD {#for-adhd}

"Everything I have to do is in my head at once, in no order, and the one thing to do now is lost in it."

Sioul cannot put order in a head, and does not try. It gives the jumble a place outside it. You say everything to an AI agent you connect, in your own words and in any order. The agent writes it into Sioul as tasks, appointments, steps of a few minutes and lists to tick, each tied to its project, and Sioul's window shows each change with **Undo**. Sioul then gives you one next step with the reason it comes now, lays out your day around your appointments, and shows time as something you can see. This page strings the places that do it into one setup and one day; each step ends with the page that says the rest.

## Before you start {#before-you-start}

- **Sioul is not a treatment.** It diagnoses nothing, treats nothing and replaces no care: ADHD's assessment and care are a clinician's ([NICE NG87](https://www.nice.org.uk/guidance/ng87) in the UK). What it can be is one of the changes around you that NICE calls environmental modifications, which suit one person and not another; whether Sioul suits you, only you can tell.
- **Sioul asks nothing about you.** No diagnosis is needed, none is asked, and nothing is inferred from what you do. Everything on this page works for anyone whose head is full.
- **The agent is someone else's program.** What it reads goes to the company that runs its model, under your own agreement with that company. Sioul decides what it may read and write: each project as its switch says, and nothing of a project you keep closed ([Before you connect one](ai-agent.md#before-you-connect-one)).
- **The agent is a shortcut, not a need.** Everything below can be done in Sioul's window; the agent spares you the sorting and the typing.

## Set it up, once {#set-it-up}

1. **The base**: one mail address, your agenda and your tasks, on your computer ([Getting started](getting-started.md)). An agent connects to Sioul on a computer; your phone then shows what it wrote, once you [share between your devices](second-device.md).
2. **Your hours**: when you work, and a time for your own admin. Your admin's steps then come in its hours, and outside them nothing of it presses you. You can ask the agent to set them: "Set my admin hours to Tuesday and Thursday, 17:00 to 18:00." It says the change first, and the window shows it with **Undo**. [Hours](hours.md)
3. **Connect an agent**: Claude Code or Claude Desktop, with `sioul mcp` ([Connecting](ai-agent.md#connecting)). Then read **Settings ▸ AI agents**: things in no project are open to agents unless you close them ([Choosing what an agent sees](ai-agent.md#choosing-what-an-agent-sees)).
4. **A few projects**, made in the window: **New ▾ ▸ A project**, a name each ("Housing", "Taxes 2026", "The car"). An agent cannot make a project; it fills the ones you made. A new project is open to agents unless you turn its switch off in its form. Three or four are enough; a task in no project is fine too. [Making a project](projects.md#making-a-project)
5. **Where the agent's tasks go**: Tasks ⚙ ▸ **New tasks go into**, the list new tasks from AI agents go into, as yours do. [A new task](tasks.md#a-new-task)
6. **How today is**, each morning if you like: **Clear**, **Haze** or **Fog**, at the top of the Tasks page. Only you know; a hazy or foggy day holds less, and fog shows only small steps. [How is today?](tasks.md#how-is-today)

## Empty your head {#empty-your-head}

Say it as it comes. Words like these work, typed into the agent:

> "I'm going to empty my head into Sioul. Sort it first: tell me what you would write as tasks, what as appointments, and into which of my projects, and ask me when you cannot tell. Write it once I say yes. Here it goes: the tax return before 30 June, I think last year's notice is in a drawer; the dentist for the filling on Tuesday at 10:30; call the insurer back about the car; my sister's birthday on the 20th, a present; the passport runs out in the spring; and the landlord wrote about the radiator, I haven't answered."

What the agent then does, with Sioul's own tools:

- **It looks before it writes**: what now is for (`now`), your projects (`list_projects`), and the tasks you have (`list_tasks`, `find`), so that nothing is written twice.
- **It sorts.** Something to do becomes a task (`add_task`); something somewhere at a set time, an appointment (`add_event`). Tasks can have a time too, so when it cannot tell which you mean, Sioul's tools tell it to ask you. A date you said becomes the date asked; a time, an address or a price you did not say is left out, never guessed.
- **It cuts the big ones into steps of a few minutes**, one action each, starting with a verb, in the order they happen (`add_steps`): "Open the drawer and find last year's notice", "Sign in to the tax site", "Check the amounts it fills in". A step without an estimate counts five minutes.
- **It ties things together**: a task waits for the one before it; a task that prepares an appointment is tied to it (`attach_to_event`), so that its date follows the appointment; the landlord's message is tied to its task (`search_mail`, `link`), so that one opens the other.
- **It writes what to carry or check as a list to tick** (`set_checklist`) on the task that prepares an appointment, and the appointment's card lists it under **Bring**: "Bring: insurance card", for the dentist. [An appointment and what leads to it](going-further.md#an-appointment-and-its-steps)
- **It files each into the project it belongs to**, among those you made.

Each thing written is said once in Sioul's status line, with **Undo**. The next sync sends tasks and appointments to your own calendar server, as any made in the window. [What an agent can prepare](ai-agent.md#what-an-agent-can-prepare)

Then ask: **"What is my next step?"** The agent reads the same answer as **Now** (`list_tasks`, view `now`): one step, why it comes now, and the one after it. In the evening it may say that your admin waits for its own hours, and it is right to.

More words that work, any day:

- "Where do I stand on my Housing project?" (its page: open tasks, and everything dated in it on one line of time).
- "What does my week look like?" (your appointments, and the steps the plan gives each day).
- "The tax return is too big: cut it into steps of five minutes."
- "Draft a short answer to the landlord saying a visit on Thursday afternoon suits me. Don't send it." (it waits in Drafts; you read it, and send it from the window).

## One next step {#one-next-step}

**Now**, on the Tasks page, shows one step, why it comes now ("Its date is 30 June: three weeks left.", "It frees two other steps."), and the one after it. When several steps are equal, Sioul picks one and says so: it does not hand you a choice. [Now](tasks.md#now)

- **Start** offers **Just two minutes** first, then 15, 25 or 45 minutes, or **Without an end**. Stopping after two minutes counts.
- **What makes it hard?** has five answers (*I do not know how to start*, *It is too big*, *I dread it*, *It is boring*, *No energy today*), each with one help: the details opened, a step added, two minutes offered, a lighter day. [What makes it hard?](tasks.md#what-makes-it-hard)
- **Not now** puts the step off until tomorrow, with no argument.
- **Done** says what it freed: "Done. This frees: Sign in to the tax site."
- Stopping offers one line, **Next time, start by…**, shown when the task comes back. [Starting, and stopping](tasks.md#starting-and-stopping)

Nothing is overdue. A date asked is said as time left, never in red; a day to start that passed says nothing; no streak, no score, no count of what was put off. **Done this week**, folded under Now, shows what got done. [Nothing is overdue](tasks.md#nothing-is-overdue)

## Time you can see {#time-you-can-see}

- **The day** lays out today: your hours by what they are for, your appointments at their times, your meals, and the plan's steps placed in the hours meant for them, with a line where now is and some time **Kept free, in case steps take longer**. It is a layout to look at, never a schedule to keep. [The day](tasks.md#the-day)
- **The focus window**, while a step runs: a disc that drains in a neutral colour, without ticking and without sound. Two minutes before the end: "Two minutes left: time to find a stopping point." [Starting, and stopping](tasks.md#starting-and-stopping)
- **Board** shows where things stand: *Free to start*, *Started*, *Waiting* (each card says for what) and *Done*. **Gantt** shows a project's tasks over their days, with the dates asked. [List, Board, Gantt](tasks.md#list-board-timeline)
- **The plan** places each step on the first day with room, after what it waits for, around your appointments, meals and rest, and learns how long your tasks really take against your first guess, recent tasks counting most, without ever saying "late". [The plan](tasks.md#the-plan), [How the plan learns](time.md#how-the-plan-learns-from-your-time)
- **Routines**: a sequence you go through often (starting your admin hour, getting ready to go out), written once with its minutes, then played one step at a time, the next one said before it comes. **The admin window** is a routine made from what is there now. [Routines](tasks.md#routines)

## A day with Sioul {#a-day-with-sioul}

Yanis, invented, works from home in the invented town of Exempleville. Work hours from 09:00 to 17:00; admin from 17:00 to 18:00 on Tuesdays and Thursdays.

- **08:40**, Monday, at the computer. Yanis empties their head to the agent: ten things, in no order. The agent asks one question: "Is the bank a call to make, or an appointment at the branch?" It shows its sorting; Yanis says yes. Eight tasks, two appointments, three tasks cut into steps; the status line says each, with **Undo**. Yanis's head has less in it, and nothing was decided yet about doing any of it.
- **09:00–17:00**, work. Nothing of the admin comes up: its steps wait for their hours.
- **Tuesday, 10:30.** The dentist. Its card lists "Bring: insurance card", ticked at the desk.
- **Tuesday, 17:00**, admin hour. **Now**: "Open the drawer and find last year's notice", about five minutes, "Its date is 30 June: three weeks left." **Start ▸ Just two minutes**; the disc drains; Yanis keeps going. **Done**: "This frees: Sign in to the tax site."
- **17:20.** The next step feels too big: **What makes it hard? ▸ It is too big** adds a step before it.
- **17:58.** "Two minutes left: time to find a stopping point." **Next time, start by…**: "the amounts on page 2".
- **18:00.** The admin hour ends; what is left keeps its place in the plan. Nothing says what was not done.
- **Thursday, 17:00.** Now opens on the amounts on page 2, with Tuesday's line above it.

## What Sioul will not do for you {#what-sioul-will-not-do}

- Diagnose, treat or coach you, or ask whether you have ADHD.
- Count what you did not do: no streak, no score, no "overdue", nothing in red.
- Send mail or texts, pay, sign or issue anything: an agent drafts, and you send from the window.
- Let an agent guess a time, an address or a price, or decide on its own whether something is an appointment.
- Let an agent make a project, or read or write a project you keep closed.
- Watch what you do to guess your state: **Clear**, **Haze** or **Fog** is yours to say.

## Not there yet {#not-there-yet}

- **An agent on a phone or a tablet**: agents connect to Sioul on a computer only.
- **A project made by an agent**: you make projects in the window.
- **A companion inside Sioul** that keeps you company during an admin session. [Not there yet](ai-agent.md#not-there-yet)
- **Tried with people with ADHD**: the research supports the design, not yet its outcome; no trial with the people it is meant for has been run.

## Why it works this way {#why-it-works-this-way}

- **Outside the head, at the moment of doing.** For ADHD, the support belongs where the work is done: time, memory and motivation held outside (Barkley 2012). NICE's guideline counts organisation, time management and motivation among what ADHD affects, and names changes to a person's surroundings, chosen for that person, among its first steps, "reinforcing verbal requests with written instructions" among its examples (NICE NG87, 2018, updated 2026). So what you say becomes written things with a place and a date.
- **Everything written down, then cut small.** CHADD, the US association of people with ADHD and their families, advises a list where "you write down every task or project that comes to mind whenever it comes up", big items broken "down into separate steps", and one calendar "for everything". Splitting a task makes it startable and its estimate truer (Kruger & Evans 2004). So the agent takes the whole jumble, and cuts it into steps of a few minutes.
- **An AI to sort, with a person to check.** In neurodivergent communities online, people with ADHD used AI chatbots to organise their train of thought, to prioritise and to break tasks into smaller steps; their main worry was false information (Carik et al. 2025). So the agent asks when it cannot tell, guesses nothing, and every change it makes shows in the window with **Undo**.
- **One step, picked, with its reason.** Too many options weigh when choosing is hard (Chernev, Böckenholt & Goodman 2015); a near, concrete step helps to start (Gollwitzer & Sheeran 2006). So **Now** picks.
- **No criticism.** Adults with ADHD meet more criticism, and lower self-compassion goes with poorer mental health (Beaton, Sirois & Milne 2022). So nothing is overdue, and nothing counts what was not done.
- **Time made visible, without a ticking clock.** Visual timers and day schedules, taught together, helped children with ADHD manage time in a randomised trial (Wennberg et al. 2018).
- **The words on this page.** Most adults with ADHD in a UK survey preferred "person with ADHD" to an identity-first term (Cooper et al. 2026), so this page says "people with ADHD".

No study has tested an agent that turns a person's jumble of thoughts into a planner's tasks, nor Sioul itself: the steps from these findings to the design are Sioul's own. More in [what the research says](../dev/research.md), findings 6, 14, 15, 18, 20, 29, 95 and 96.
