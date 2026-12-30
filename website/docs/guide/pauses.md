---
description: What you say about now in Sioul, and what comes first - the card Now behind the status line's door (I'm eating, I'm working, Free time, Work done, what reaches you); Free time, to take a good moment, makes now leisure, and the working time it takes moves the end of today's work later, within limits, for light steps only; Too much, for a moment that overwhelms, holds everything, asks nothing, sends nothing, moves no work into the evening, and makes the rest of the day lighter.
---

# Free time and Too much

The status line (the window's title bar on a computer, the line at the bottom on a phone) starts with one door that says what now is for; behind it, the card **Now** holds everything you can say about now, **Free time** among it, for a good moment you want to take: the weather is fine now, the energy is there now. **Too much**, apart at the very end of the line, an open hand, is for a moment that is too much. They are in different places, have different names and looks, and do different things, so that one is never taken for the other. **Too much** keeps its words on a phone too: one press away, always.

Both act on your day's plan: when today's work ends, how much today holds, and what goes to later days.

Sioul is not an emergency service. It does not watch you, and it acts only when you press one of them.

## What you say about now {#what-you-say-about-now}

A click or a tap on the status line's door, or ++f8++, opens the card **Now**: one list of lines, each a thing you say. A line not lit says at its right the end it takes ("lunch, until 14:13", "1 h"), and ⇕ when there are other ends or choices. One press says it; the card closes, and the status line says what was done, with **Undo**. A lit line (✓) is what holds now, whoever or whatever turned it on, with at its right the one word that ends it. Nothing else: no title, no sentence, nothing the door already says.

- **I'm eating**: which meal, until when; ⇕ for today's other meals, and at a meal's time **Later** and **Not today**. Lit, **I've finished**; ⇕ **Rather: dinner** ([I'm eating now](health.md#im-eating-now)).
- **I'm sleeping**, always: by day a nap, in the evening the night ("nap, until 14:30", "night, until 7:00"); ⇕ for the other. Lit, **I'm getting up**.
- **I'm working**, outside work hours: until the end of this time; ⇕ **1 h**, **2 h**, **Until tonight** ([I'm working](hours.md#work-now)). Lit, **Back to the plan**.
- **Free time**: until you come back, or after the meal while you eat one you started. Lit, **Back to the plan**; ⇕ **Keep my usual end** when it applies.
- **Work done**, in work or admin hours. Lit, **Back to the plan**.
- **Where I stopped…**: one line on where you were, for when you are back.
- A thin line, with ⚙ at its end, which opens Settings ▸ What reaches you; on a device that does not share the time, it says **On this device only**.
- **Do not disturb** (1 h), **Let everything through** (15 min) and, while a phone of yours screens calls, **Expecting a call** (1 h): each ⇕ holds the same four ends, **15 min**, **1 h**, **Until 15:55** (the end of the time you are in) and **Until I turn it off**. Lit, **Stop**. Never Do not disturb and Let everything through at once ([What reaches you](notifications.md#the-button-and-its-card)).
- **Show the held notifications**: on a phone, "Show the 3 held notifications", when it holds some; on a computer, "Show the phone's held notifications", while a phone gives Sioul its notifications. They come back once, without a sound; nothing else changes.
- On a phone, **Sounds…**, which have no room in its line.

During **Too much**, the card holds one line, lit: **Too much**, with **Come back**.

The tab key reaches the door, then the line's other buttons, then **Too much**. Enter, Space or the down arrow opens the card, and F8 opens it from anywhere. In it, ↑ and ↓ go from line to line, Enter or Space says a line with the end shown, → or the Menu key opens its ⇕; Escape closes the ⇕, then the card, and gives the door the focus back. No letter key anywhere. A long press on the door, or the pointer resting on it, shows what reaches you now, in a sentence.

### What comes first {#what-comes-first}

One rule: what you say comes before the plan. What you say last replaces what you said before, except a meal, which fits inside it: what you were doing comes back after it. The night and **Too much** come before everything.

- **I'm working** said during Free time ends Free time and starts at once; Free time said after **I'm working** ends it for good, and coming back from Free time brings back your hours, not the work you said before.
- A meal you start fits inside: during it, **I'm working** is not offered (it would change nothing until the meal ends), and **Free time** says it begins after the meal.
- **I'm working** until the end of this time goes over a usual meal and a time for you; for an hour, two or until tonight, it stops at them, and comes back after them.
- Free time said after **Work done** comes back to the day closed.

Each rule has its test in Sioul's code, and the developers' notes keep them in one table ([docs/pauses.md](../dev/pauses.md#what-you-say-and-what-comes-first)).

## Free time {#free-time}

Say **Free time** in the card **Now** and now is leisure, whatever the hour, until you come back from it.

- **Who reaches you**: your safe senders' calls and messages, their mail shown without a notification, and your Always through people. To keep even your safe senders away, press **Do not disturb** in the card during Free time; every time, Free time's **Nothing at all**, in Settings ▸ What reaches you ▸ **Do not disturb comes on by itself**. Doses, the codes you asked for and the notices of your meals, naps and night still come: Free time rests your work, not your meals nor your sleep. What waits, and what still comes: [What reaches you, by time](notifications.md#by-time).
- **What is offered**: the Tasks page shows "Free time" and, under "If you want:", your own leisure items, in the order you made them, eight at most. Nothing to finish, no next step, no timer. Movement and exercise are among them unless you turn **Offer movement and exercise** off in [Settings ▸ Pauses](settings.md#pauses); with **Even days** on (for an illness that limits your energy), they are off unless you turn them on.
- **A focus session** running stops when you press it, and counts; Sioul offers a line on where you stopped.
- **The night comes first**: Free time ends by itself when your night begins (or at midnight without one), and a nap in it is a nap.
- **While it lasts**, the plan already lays today as if you came back now, the end of work moved.

In the same card, **I'm eating** starts a meal now, whatever the clock says, over Free time while it lasts: [I'm eating now](health.md#im-eating-now).

### The end of the work day {#the-end-of-the-work-day}

When Free time takes some of your working hours, the end of today's work moves later by as much, and Sioul says it once as you come back: "Today, work runs until 19:00." Then:

- **As much as it took**: the working time Free time took, as the plan counts room, without the meals, naps and events in it. Free time outside your working hours moves nothing; two in a day add up.
- **It never goes past** an hour before you wind down for the night, your latest end of work (two hours after your usual end, unless you set **Latest end of work** in [Settings ▸ Pauses](settings.md#pauses)), the room the evening's time for you needs before the night, or midnight. It goes around the evening's events, meals and admin hours.
- **Only light steps** go after your usual end; the day holds no more than before: what no longer fits goes to the next days, as the plan always lays it.
- **Keep my usual end**, beside that sentence or in the card's first row, leaves the end where it was, no reason asked: "Work ends at 17:00, as usual." Turn **The end of work moves** off in the settings to make it always so.
- **Sioul ends it**: at the moved end, work rests, as after any work day. **Work done** ends it earlier, as any day.
- Nothing is counted: no hours owed, no countdown, no record of your pauses.

## Too much {#pause}

### Set it up on a calm day {#set-it-up-on-a-calm-day}

In [Settings ▸ Pauses](settings.md#pauses), take your time:

- **What helps you**: in your own words, one thing a line. A line with a link or a file's path opens it from the pause: a playlist, a folder of photos, an app's page.
- **A line for the pause**: one line of yours, shown on the screen.
- **Recordings to rest by**: the folder of your notes whose recordings Sounds offers under **Your recordings**, written as Folder/Inside; left empty, a folder named "sounds".
- **Breathing guide**: off unless you turn it on; then a slow shape to breathe with, shown only when you tap it, the breath out longer than the breath in, at the pace you set in **Breaths a minute** (six, unless you change it; from three to ten).
- **Coming back**: the rest of the day lighter (as a hazy day), no more work that day, or as planned.
- **Numbers for**: the country whose emergency number and crisis line show while everything is on hold; unless you choose, the country of your phone numbers.
- **Try the screen "Everything is on hold"** shows it as it will be. Nothing is held.

**What comes during a pause** is set in What reaches you: doses, your events' alarms and, on a phone, Sioul's reminders before them, the codes you asked for, and your Always through people's calls and messages; the rest waits until you come back. On a computer, only what is to do comes then ([What reaches you](notifications.md#to-know-or-to-do)): the agenda shows the rest. The table **What comes when, worked out**, in Settings ▸ [What reaches you](notifications.md#by-time), says it in its **Pause** column; an exception there, **What** Doses, **Later** at Pause, makes dose reminders wait until you come back, reminded once then ([Doses](notifications.md#doses)).

### Press it {#press-it}

**Too much** asks nothing. It is the open hand at the very end of the status line, apart from everything else, a thin line on each side so that it never sits against the window's buttons; on a keyboard that has one, the Pause key does the same; on a computer, the tray's menu has it too. Everything Sioul shows is held, on all your devices: nothing new on screen, no notification but dose reminders (unless you chose otherwise), your events' alarms (and on a phone their reminders), the codes you asked for, and your Always through people's calls and messages ([What reaches you, by time](notifications.md#by-time)). Free time, if it was on, ends there. A focus session running stops and counts. Today's end of work stays your usual one, even if Free time had moved it: the work of the paused hours goes to later days, never into your evening. The phone itself stays free: calls, other apps, emergency calls.

On Android, **Too much** is also among the quick settings, and at a long press on Sioul's icon: both open Sioul on its screen, and never end it. On a locked phone, the quick setting asks to unlock first.

### The screen {#the-screen}

Sioul's window is covered with a few lines: "Everything is on hold. Sioul is keeping everything on hold: mail, tasks, messages. Nothing new will show here until you come back. Sioul asks nothing of you until then." While dose reminders come, a line says so: "Dose reminders still come." Under them: your line, **What helps you** (your list, folded until you open it), the breathing guide if you turned it on, and one quiet line with the emergency number and the crisis line of your country, one tap to call each; **Other numbers** unfolds the rest. One button, **Come back**: no code, no question.

### Coming back {#coming-back}

"You are back. Nothing was lost." The rest of the day is as you chose in the settings:

- **Lighter, as a hazy day**, unless you chose otherwise: today holds no more than a hazy day ([How is today?](tasks.md#how-is-today)), less room and one heavy step at most. "The rest of today is lighter.", while today's work is not over.
- **No more work today**: the work day closes, as with **Work done**. "Work waits until tomorrow at 09:00."
- **As planned**: nothing changes.

When tomorrow is a working day, "Tomorrow can be lighter too.", with **Lighten tomorrow**, which makes tomorrow lighter, as a hazy day; doing nothing changes nothing. **Continue** shows Sioul again. What was held comes back slowly: the Porch opens at your next admin hours (else your next working hours, else tomorrow morning), or when you open it. Nothing asks what happened, nothing rates it, and closing the day in the evening does not mention it.

For ten seconds the status line offers **Undo**: as if **Too much** had not been pressed.

Sioul keeps only when the last pause began and ended; **Forget the last pause**, in the settings, takes even that away.

## Telling them apart {#telling-them-apart}

| | Free time | Too much |
|---|---|---|
| For | a good moment you choose | a moment that is too much |
| Who reaches you | your safe senders and your Always through people, or your Always through people only | your Always through people's calls and messages; dose reminders, your events' alarms and the codes you asked for |
| The window | as usual, leisure in view | covered, a few lines |
| Work | the end of the day moves later, within limits | goes to later days, never into the evening |
| After | work until the moved end, light steps only past the usual one | the rest of today lighter, closed or as planned; tomorrow lighter if you ask |
| It asks | nothing; one key keeps your usual end | nothing |

From Free time, **Keep my usual end** turns it into a pause that moves nothing: pressed at a bad moment, it never costs you an evening.

## Notifications and do-not-disturb {#do-not-disturb-on-every-device}

<span id="silencing-the-phone-and-the-computer"></span>During a pause and in Free time, Sioul's own notifications wait on all your devices, and each device silences itself as far as its system lets it. What waits and what still comes: the **Pause** and **Free time** columns of What comes when, worked out, in [What reaches you](notifications.md#by-time); what each phone and computer does: [Do not disturb on every device](notifications.md#what-each-system-does).

## What Sioul does not do {#what-sioul-does-not-do}

- It sends nothing: no message, no call, no location, to anyone.
- It does not watch you and cannot tell how you are: nothing starts a pause but your press.
- It is not a medical tool and not an emergency service. In danger, call the emergency number of your country; the pause's screen shows it.

## Why it works this way {#why-it-works-this-way}

- Acute stress narrows working memory and flexibility (Shields, Sazma & Yonelinas 2016), and much of what is said is forgotten at once (Kessels 2003). So the pause is set up beforehand and takes one press: it asks nothing, shows nothing new, and says a few literal sentences.
- Trying to relax under load raises arousal (Wegner, Broome & Blumberg 1997), so nothing tells you to calm down. Single-session debriefing helped nobody (Rose et al. 2002), so nothing asks what happened. No study has tested a pause button.
- **Too much** is your own words for the moment, as **I'm eating** is: no claim of Sioul's about you, nothing medical, nothing about help coming. Words such as "emergency" or "SOS" suggest an emergency service, which Sioul is not ([the research](../dev/research/emergency-pause.md), P28), and putting a feeling into words is itself a known way to lower it (affect labelling: Lieberman et al. 2007; Torre & Lieberman 2018). Until 15 December 2026 it was called "Pause", which read as a coffee break.
- **Different names, places and looks** keep the two apart (Norman 1981, on mode errors): Free time inside the card, Too much always in sight, at the same place.
- **One door, the state on its face.** A bar that holds what now is for, with what reaches you only when it is not as usual, keeps the state in view (Nielsen's first and eighth heuristics); everything you can say about now is behind it, where its way back is too. The price is a second press: hidden choices are used less and found more slowly on websites (Pernice & Budiu 2016); you press these daily, and **Too much** stays out of any card. The last choice replacing the earlier one, and ends chosen beforehand ("For 1 hour", "Until this evening"), are how Apple's Focus works.
- Control over one's own working time improves the balance between work and the rest of life (Nijp et al. 2012), and pleasant weather lifted mood only in people who spent more than half an hour outside (Keller et al. 2005). So Free time is one press, and the work day may end later by as much, never into the wind-down.

More in [what the research says](../dev/research.md), findings 32 and 33, and in the notes on [the pause](../dev/research/emergency-pause.md) and [Free time](../dev/research/global-pause.md).

## Compared with other apps {#compared-with-other-apps}

iOS's Focus and Android's Focus mode filter people and apps, on a schedule or for a while, and know nothing of your work plan. Motion's Flexible Hours and Structured's Replan lay the day's tasks again in the hours left. Tiimo shows the day as a timeline, for neurodivergent people, with a focus timer. None was found that pauses work and moves the end of the work day by the pause's length. None of these features has a published study of its effect that was found, and neither has Sioul's.

As of October 2026, from each product's own pages, some read through other guides or reviews ([the research](../dev/research/global-pause.md), §6.1).
