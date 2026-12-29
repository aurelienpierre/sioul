---
description: Sioul for people with ADHD - two times kept apart, a weekly time to plan and short daily course corrections, then one step at a time; empty your head to an AI agent at the planning time, and Now gives the next step with its reason while you do. The exact words to say, and a week lived with it.
---

# Sioul for people with ADHD {#for-adhd}

"Everything I have to do is in my head at once, in no order, and the one thing to do now is lost in it."

Many people with ADHD find it easier to plan and to do at different times. Deciding what matters, in what order and by when, asks you to hold the whole picture and weigh it. Doing one step asks you to forget the rest for a while. Sioul keeps the two apart. Once a week, at a time you choose, you empty your head and decide; an AI agent you connect can do the sorting and the typing for you. Each day, a few minutes correct the course. The rest of the time, Sioul shows one step, with the reason it comes now, and nothing asks you to decide again until the next planning time. This page strings the places that do it into one setup and one week; each part ends with the page that says the rest.

## Two times, kept apart {#two-times}

| | The planning time | The doing time |
|---|---|---|
| When | Once a week, at a set time (for example, Monday at 09:00), about 45 minutes; and a few minutes each day | The rest of your working and admin hours |
| What you do | Empty your head, look at the week, decide what matters, cut big tasks into small steps, give dates and order | One step, then the next |
| Where in Sioul | The agent, the Porch, Agenda ▸ Week, Tasks ▸ List, Board and Gantt, each project's page | Tasks ▸ **Now**, the focus window, a routine played step by step |
| What you leave aside | Doing: a thing you notice becomes a task, done later | Deciding again: a new idea becomes one line, sorted at the next planning time |

The day of the week is yours. What matters is that the planning time comes back at the same moment, so that you do not have to decide when to decide.

## Set it up, once {#set-it-up}

1. **The base**: one mail address, your agenda and your tasks, on your computer ([Getting started](getting-started.md)). An agent connects to Sioul on a computer; your phone and your tablet then show what it wrote, once you [share between your devices](second-device.md).
2. **Your hours**: when you work, and a time for your own admin, in **Settings ▸ Hours**. Your admin's steps then come in its hours, and outside them nothing of it presses you. **Hours for household chores**, in the same place, give the dishes and the laundry their room without taking your admin's. [Hours](hours.md)
3. **The planning time, as an appointment with yourself**: **New ▾ ▸ An event**, "Plan the week", on Monday from 09:00 to 09:45 (or the day and hour you choose), repeating every week, with a reminder if you want one. The plan lays no step in an event's time. In an agenda that counts as busy time (Agenda ⚙ ▸ **Your agendas**), and with **While busy** on under **Do not disturb comes on by itself**, nothing but what you always let through reaches you while it lasts. [Events](agenda.md#events), [Busy](notifications.md#busy)
4. **The daily course correction**: the first ten minutes of your working or admin hours, each day you have some ([below](#each-day)). If you prefer a fixed time, make it an event too, "Today's course", ten minutes, repeating on the days you work.
5. **Time for you**: in **Settings ▸ Hours ▸ Time for you**, **Keep a time** for an evening or two. The plan lays nothing in it, work and admin wait, and a full week cannot eat it. [Time for you](time-for-you.md)
6. **Connect an agent**, if you want one: Claude Code or Claude Desktop, with `sioul mcp` ([Connecting](ai-agent.md#connecting)). Then open, in **Settings ▸ AI agents**, what it should reach to sort your head: **Tasks, routines and reminders**, **Agenda** and **Projects** in **Read and write**, and **Mail and drafts** in **Read** if it should find the messages things come from.
7. **A few projects**: **New ▾ ▸ A project**, a name each ("Housing", "Taxes 2026", "The car"), or ask the agent to make them. Open each to agents in **Settings ▸ AI agents**, or the agent cannot write into it. Three or four are enough; a task in no project is fine too. [Making a project](projects.md#making-a-project)
8. **Where the agent's tasks go**: Tasks ⚙ ▸ **New tasks go into**, the list new tasks from AI agents go into, as yours do. [A new task](tasks.md#a-new-task)
9. **Two routines to play**, one step a line, so that the order of the planning time is never to remember: each a task whose steps are its list to tick, made a routine with **Make it a routine** in its card's ⋮. They wait in the tab **Routines** of Tasks, where ▶ (**Go through it step by step**) plays each one step at a time:
    - "Plan the week": *Empty my head*, *Read what waits on the Porch*, *Look at the week's appointments*, *Cut what is too big*, *Give dates and an order*, *Pin two or three steps to a time*, *Look at the week again*, *Stop here*.
    - "Today's course": *Say how today is*, *Look at the day*, *Start the first step*.

    The agent can write them for you: "Make me a routine called Plan the week with these steps: …" [Routines](tasks.md#routines)

10. **Reading**, if it helps: **Settings ▸ Display ▸ Font** sets the whole window's font, Atkinson Hyperlegible Next and OpenDyslexic among the choices; **How text reads**, on the same page, sets the size and the line spacing of long text. [Display](settings.md#display)

## The weekly planning time {#the-weekly-planning-time}

Play "Plan the week" when its event begins. Each part below is one of its steps.

**Empty your head.** Say everything as it comes, to the agent. Words like these work:

> "This is my planning time. I'm going to empty my head into Sioul. Sort it first: tell me what you would write as tasks, what as appointments, and into which of my projects, and ask me when you cannot tell. Write it once I say yes. Here it goes: the tax return before 30 June, I think last year's notice is in a drawer; the dentist for the filling on Tuesday at 10:30; call the insurer back about the car; my sister's birthday on the 20th, a present; the passport runs out in the spring; and the landlord wrote about the radiator, I haven't answered."

What the agent then does, with Sioul's own tools:

- **It looks before it writes**: what now is for (`now`), your projects (`list_projects`), and the tasks you have (`list_tasks`, `find`), so that nothing is written twice.
- **It sorts.** Something to do becomes a task (`add_task`); something somewhere at a set time, an appointment (`add_event`). When it cannot tell which you mean, Sioul's tools tell it to ask you. A date you said becomes the date asked; a time, an address or a price you did not say is left out, never guessed.
- **It cuts the big ones into steps of a few minutes**, one action each, starting with a verb, in the order they happen (`add_steps`): "Open the drawer and find last year's notice", "Sign in to the tax site", "Check the amounts it fills in". A step without an estimate counts five minutes.
- **It ties things together**: a task waits for the one before it; a task that prepares an appointment is tied to it (`attach_to_event`), so that its date follows the appointment; the landlord's message is tied to its task (`search_mail`, `link`), so that one opens the other; what to carry goes on a list to tick (`set_checklist`), which the appointment's card shows under **Bring**.

Each thing written is said once in Sioul's status line, with **Undo**. [What an agent can prepare](ai-agent.md#what-an-agent-can-prepare)

Without an agent, **New ▾ ▸ A task** takes one line each, and nothing else needs filling: the sorting is then the next steps' work.

**Read what waits on the Porch.** What came in during the week and asks something: **Add ▾ ▸ A task** on a message makes its task, tied to it. [The Porch](porch.md)

**Look at the week's appointments**, in Agenda ▸ **Week**. For each, ask what it needs before: a task tied to it with **+ ▸ To do before** on its card, the time to get ready under **Preparation and tidying up**, and the way there with **Journey**, in the same **+**, so that the time to get there is in the plan and the appointment says when to leave. For an appointment with others whose calendars you have, **Find a time…**, in its hours, proposes times free for all of you. [A task before an event](tasks.md#a-task-before-an-event), [Time to get ready, get there and come back](agenda.md#time-around-an-event), [Free together](agenda.md#free-together)

**Cut what is too big, and give dates and an order**, in Tasks ▸ **List** or **Board**. **Board** shows what is free to start, started, waiting (each card says for what) and done; **Gantt** shows one project over its days, with its dates asked. A step that must wait for another gets a wait; something that cannot wait for a better day, a child's bag before school, gets **Not negotiable** in the pill of its date. A step that needs an open office, daylight or dry weather says so under **Where and when** on its card (**Only while it is open**, **In daylight**, **In dry weather**): the plan lays it only then, and **Now** does not offer it while it cannot be done. Each project's page says where it stands: what should be true at the end, its next step, what it waits for and its next date. Ask the agent if you prefer: "Where do I stand on my Housing project?" [List, Board, Gantt](tasks.md#list-board-timeline), [In daylight, in dry weather](tasks.md#in-daylight-in-dry-weather), [Projects](projects.md)

**Pin two or three steps to a time.** For the steps that matter most this week, **Put off… ▸ Do at…** gives a day and an hour: "Tuesday at 17:00, I open the drawer." A step pinned has its block in your calendar, and the plan lays the others around it. Pin few: the plan places the rest by itself. [Pinned to a time](tasks.md#pinned-to-a-time)

**Look at the week again**, in Agenda ▸ **Week**: the plan laid the steps in your hours, around your appointments, your meals and your time for you. If a day is too full, a task can wait under **When you say so** (tag it `someday`), or go to the next week by its day to start. When a date will not hold, the task says so once, with what would keep it: doing it sooner, making it smaller or handing it over. [The plan](tasks.md#the-plan)

**Stop here.** The planning is done until next week. Something you notice now becomes a task, not a start.

## Each day: a short course correction {#each-day}

A few minutes, not a second planning time. Play "Today's course", or go through it from memory:

1. **How is today?** At the top of the Tasks page: **Clear**, **Haze** or **Fog**. Only you know. A hazy day keeps less for today, a foggy one shows only small steps. [How is today?](tasks.md#how-is-today)
2. **Look at the day**, in Tasks ▸ **The day**: your appointments at their times and the steps the plan gives today, in the hours meant for them. Drag a step to another time if the day is wrong; it is pinned there. If a plan that moves through the day unsettles you, **Steady** (Tasks ⚙ ▸ **How the plan follows changes**) keeps today's order as it was first planned; **Plan again** plans it anew. [The day](tasks.md#the-day), [The plan](tasks.md#the-plan)
3. **Start the first step**, from **Now**. From here on, you are doing.

What does not belong here: moving next week's tasks, making new projects, reading every task. If the week changed a lot, write one line for the next planning time ("Housing: the landlord's visit moved everything") and keep to today.

**At the end of the day**, **Work done for today**, at the foot of Now, opens a short sheet: how the day felt, whether the mix was too much, about right or too empty, and a note if you like. Then it asks for the first step when work comes back, in your own words: "After breakfast, open the form". The next working day opens on it. Every answer is optional, nothing compares what was planned with what was done, and the plan learns from the mix what a day holds for you. [The end of the day](tasks.md#the-end-of-the-day), [What a day holds](tasks.md#what-a-day-holds)

## Doing: one step at a time {#one-next-step}

**Now**, on the Tasks page, shows one step, why it comes now ("Its date is 30 June: three weeks left.", "It frees two other steps."), and the one after it. When several steps are equal, Sioul picks one and says so: it does not hand you a choice. [Now](tasks.md#now)

- **Start** offers **Just two minutes** first, then 15, 25 or 45 minutes, or **Without an end**. Stopping after two minutes counts.
- **The focus window** stays on top while you work elsewhere: a disc that drains in a neutral colour, without ticking and without sound. Two minutes before the end: "Two minutes left: time to find a stopping point." [Starting, and stopping](tasks.md#starting-and-stopping)
- **Busy while I work on it**, on the task's panel: while its timer runs you are busy, and with **While busy** on under **Do not disturb comes on by itself**, do-not-disturb holds on every device. [Busy](notifications.md#busy)
- **What makes it hard?** has five answers (*I do not know how to start*, *It is too big*, *I dread it*, *It is boring*, *No energy today*), each with one help: the details opened, a step added, two minutes offered, a lighter day. [What makes it hard?](tasks.md#what-makes-it-hard)
- **Not now** puts the step back for later today; **Not today** puts it off until tomorrow, with no argument.
- **Done** says what it freed: "Done. This frees: Sign in to the tax site."
- **Stopping** offers two lines, each optional: **What was done this time…** and **Next time, start by…**, shown when the task comes back. **Where I stopped…**, in the card that opens from the status line's door, leaves one line at any time, shown again when you come back.
- **In the background**, beside **Pause** and **Stop**: for a step that goes on without your hands (a washing machine, an answer you wait for). It calls you back once, at the time you chose, and you take another step meanwhile. [In the background](tasks.md#in-the-background)
- **A new idea while you work**: one line on Tasks ▸ **The day**, which stays a line until you make it a task, or **New ▾ ▸ A task**; then back to the step. It waits for the next planning time; you do not have to sort it now. [The day](tasks.md#the-day)

Ask the agent, while you do, only one thing: **"What is my next step?"** It reads the same answer as **Now** (`list_tasks`, view `now`). In the evening it may say that your admin waits for its own hours, and it is right to.

Nothing is overdue. A date asked is said as time left, never in red; a day to start that passed says nothing; no streak, no score, no count of what was put off. **Done this week**, folded under Now, shows what got done. [Nothing is overdue](tasks.md#nothing-is-overdue)

## A week with Sioul {#a-day-with-sioul}

Yanis, invented, works from home in the invented town of Exempleville. Work hours from 09:00 to 17:00; admin from 17:00 to 18:00 on Tuesdays and Thursdays; "Plan the week" on Mondays from 09:00 to 09:45.

- **Monday, 09:00.** The event begins; Yanis plays "Plan the week". Ten things go to the agent, in no order. The agent asks one question: "Is the bank a call to make, or an appointment at the branch?" It shows its sorting; Yanis says yes. Eight tasks, two appointments, three tasks cut into steps; the status line says each, with **Undo**. On the Porch, the landlord's message gets its task. In the Week, the dentist on Tuesday gets "Bring: insurance card". Yanis pins "Open the drawer and find last year's notice" to Tuesday at 17:00.
- **09:45.** The sequence says *Stop here*. Work begins; Yanis does not open the tax site, though it is tempting.
- **Tuesday, 09:00.** Today's course, four minutes: **Haze**; the day shows the dentist at 10:30 and the drawer at 17:00; **Now** gives the first work step.
- **10:30.** The dentist. Its card lists "Bring: insurance card", ticked at the desk.
- **14:10.** An idea about the car insurance: one line in **New ▾ ▸ A task**, then back to work.
- **17:00**, admin hour. **Now**: "Open the drawer and find last year's notice", about five minutes. **Start ▸ Just two minutes**; the disc drains; Yanis keeps going. **Done**: "This frees: Sign in to the tax site."
- **17:58.** "Two minutes left: time to find a stopping point." **Next time, start by…**: "the amounts on page 2".
- **18:00.** **Work done for today**: the mix was about right; first step when work comes back, "Reply to the client's mail". Nothing says what was not done.
- **Thursday, 17:00.** Now opens on the amounts on page 2, with Tuesday's line above it.
- **Next Monday, 09:00.** The car insurance line from Tuesday is sorted then, with the rest.

## Why it works this way {#why-it-works-this-way}

- **Planning and doing at different times.** Choosing a goal and carrying it out call on two different states of mind: weighing options asks for open, broad attention; carrying out a step asks for narrow attention on when, where and how, and planning a step "would suffer from an ongoing reevaluation" of whether it is worth it (Keller, Bieleke & Gollwitzer 2019, after Heckhausen & Gollwitzer 1987). Each state carries over to what comes next, and people in the second one kept longer at a task that was both wanted and hard, or easy but unwanted, and let go sooner when keeping at it served nothing (Brandstätter & Frank 2002). Adults with ADHD have, on average, a moderate difference in working memory (Alderson et al. 2013, 38 studies), which makes holding the whole picture while acting harder. No study has tested keeping planning and doing apart in ADHD: the step from these findings to a weekly planning time is Sioul's own.
- **A regular time to plan.** The programmes that helped adults with ADHD in randomised trials teach a calendar and a task list, tasks cut into manageable pieces and priorities, in weekly sessions where the week's practice is reviewed (Safren et al. 2010; Knouse & Safren 2010; Solanto et al. 2010, whose sessions start with "mechanics of planner use"). The evidence for these programmes is encouraging but of low quality, and short-term (Cochrane review, Lopez et al. 2018). CHADD, the US association of people with ADHD and their families, advises to "set a scheduled time each day to do your daily planning" and to "put it on your calendar until it becomes a habit". So the planning time is an appointment, at the same time each week, and each day has its few minutes.
- **A plan with a when.** "When X, I do Y" plans raise follow-through (Gollwitzer & Sheeran 2006), with a large effect across people with mental health problems (Toli, Webb & Hardy 2016, 29 experiments), and in children with ADHD (Gawrilow & Gollwitzer 2008). So a few steps are pinned to a time, and the end of the day asks for tomorrow's first step in your words.
- **Outside the head, at the moment of doing.** For ADHD, the support belongs where the work is done: time, memory and motivation held outside (Barkley 2012). NICE counts organisation and time management among what ADHD affects, and names changes to a person's surroundings, "reinforcing verbal requests with written instructions" among them (NICE NG87). So what you say becomes written things with a place and a date, and **Now** gives the step when it is time.
- **Everything written down, then cut small.** Splitting a task makes its estimate truer (Kruger & Evans 2004), and the programmes above teach it for tasks too big to start. People with ADHD used AI chatbots to organise their thoughts and break tasks down, and worried most about false information (Carik et al. 2025). So the agent takes the whole jumble, asks when it cannot tell, guesses nothing, and every change shows with **Undo**.
- **One step, picked, with its reason.** Too many options weigh when choosing is hard (Chernev, Böckenholt & Goodman 2015). So **Now** picks, and choosing again waits for the planning time.
- **Time learned, not guessed.** Timing differs in ADHD on average, in estimating and reproducing durations (Marx et al. 2022), less consistently in adults (Mette 2023). So the plan learns how long your tasks really take, and visual timers stay silent (Wennberg et al. 2018).
- **No criticism.** Adults with ADHD meet more criticism, and lower self-compassion goes with poorer mental health (Beaton, Sirois & Milne 2020, 2022). So nothing is overdue, and the end of the day compares nothing.
- **The words on this page.** Most adults with ADHD in a UK survey preferred "person with ADHD" (Cooper et al. 2026), and "many people with ADHD" says that this is common, not true of everyone.

More in [what the research says](../dev/research.md), findings 6, 14, 15, 18, 20, 29, 95, 96, 101 and 102.
