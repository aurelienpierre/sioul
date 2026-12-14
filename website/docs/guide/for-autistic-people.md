---
description: Sioul for autistic people - fewer decisions and less on screen; the presets on from the start; processes said once in words and written as rules by an AI agent, which you read and turn on yourself after seeing what they would have done; days that keep their shape, quiet by default, calls screened and writing before calls. What it is not (a treatment), the exact words to say, a day lived with it, and what Sioul will not do.
---

# Sioul for autistic people {#for-autistic-people}

"I can do my admin when it comes the same way each time and says what it wants, and when nothing jumps at me."

Sioul keeps your admin in a few places that keep their shape, shows the least it can, and does the repeated parts by itself, the way you said once. What happens by itself is a rule, written in one sentence, which you read before it acts. An AI agent can write those rules from your own words, but only you turn one on. This page strings the places that do it into one setup and one day; each step ends with the page that says the rest.

## Before you start {#before-you-start}

- **Sioul is not a treatment**, nor a program about autism. It diagnoses nothing and changes nobody. It tries to keep, for anyone, what NICE asks professionals to keep for autistic adults: "predictability, clarity, structure and routine", a calm sensory setting, and few decisions to make ([NICE CG142](https://www.nice.org.uk/guidance/cg142)).
- **Sioul asks nothing about you.** No diagnosis is needed or asked, and nothing is inferred from what you do: what changes is what you set.
- **The words on this page.** It says "autistic people", the term most autistic adults choose in surveys, in English as in French. If you prefer another, Sioul's window calls nobody by a diagnosis anyway.
- **The agent is optional, and it is someone else's program.** What it reads goes to the company that runs its model. Sioul decides what it may read and write, project by project ([Before you connect one](ai-agent.md#before-you-connect-one)). Everything below can be done in the window.

## Set it up, once, on a calm day {#set-it-up}

1. **Your hours**: when you work, and a time for your own admin, the same each week. The Porch opens only in those hours and says until when ("Admin time until 11:30: offices, bills, letters."); outside them it shows what now is for, and no count of what waits. You can ask the agent: "Set my admin hours to Monday and Thursday, 10:00 to 11:30." [Hours](hours.md), [When it opens](porch.md#when-it-opens)
2. **What reaches you**: Settings ▸ What reaches you ▸ **Start from** ▸ **Quieter**. In your leisure and meals, your safe senders' mail is then shown, never told, and your contacts' and groups' messages come at the gathered times; under do-not-disturb, every text is held. Add an exception only where something differs. [Where you start from](notifications.md#presets)
3. **Do-not-disturb by itself**: in the same page, **Do not disturb comes on by itself** ▸ **While I sleep**, and during the pauses (on already). [What turns it on](notifications.md#what-turns-it-on-by-itself)
4. **Calls**, on a phone: **Settings ▸ Calls**, **Numbers not in your contacts** and **Hidden numbers** ▸ to your voicemail. The Porch says afterwards who called, with **Text back**. When you expect a call from a number you may not know, **Expecting a call** lets it ring. [The call screening](calls.md#the-call-screening), [Expecting a call](calls.md#expecting-a-call)
5. **The least on screen**:
    - Settings ▸ Display ▸ **Show the places' names beside their icons**, if words read more easily than icons; **How text reads** sets the font, its size and the line spacing of long text. [Display](settings.md#display)
    - Behind the Sites page's ⚙, **Calmer colours on sites** softens the loud colours of the sites you pin. [Colours](sites.md#colours)
    - On a phone, Settings ▸ Display ▸ **Details on the home screen** off: Sioul's cards on the home screen then name nothing.
    - **Time for you**, the two half hours the day keeps free, can be turned off in the Tasks ⚙ if empty slots trouble the day's shape. [The day](tasks.md#the-day)
6. **The presets, on from the start.** Sioul comes with rules that run until you turn them off: a refused payment becomes a task to pay again, sending a message written from a task marks that task done, a sign-in notice is filed with its code, a site's notices fold into one row on the Porch, a paper to renew and a contract's notice are told once. Each has its row and its switch on the **Rules** page, in the bar with Accounts and Settings; nothing to set. [Presets](rules.md#presets)
7. **The Pause**, set up now rather than when it is needed: Settings ▸ Pauses ▸ **What helps you**, a line of your own for the pause screen, and what the rest of the day holds when you come back. **Try the pause screen** shows it. [Set it up on a calm day](pauses.md#set-it-up-on-a-calm-day)
8. **Routines**, for a sequence you go through often (opening your admin hour, getting ready to go out): written once, a step a line with its minutes, then played one step at a time, the next one said before it comes, nothing counted. [Routines](tasks.md#routines)

## Rules written for you, read before they act {#rules-written-for-you}

When something keeps coming back and asks the same of you each time, say it once, in plain words, to an agent you connected ([Connecting](ai-agent.md#connecting)). Words like these work:

> "Each month my landlord's rent notice comes into my Housing project. When one arrives, I want a task to pay the rent, from my model *Pay the rent*, due three days later. Write it as a rule, leave it off, and tell me in one sentence what it will do."

What happens then:

1. **The agent reads what exists**: your rules (`list_rules`) and what a rule can watch and do (Sioul's catalogue of rules), so that it writes no twin of a rule you have.
2. **It writes the rule, off** (`edit_rule`). A rule an agent writes is saved off and marked as an agent's. It must hold to a project you opened to agents ("its project is Housing"), it never changes what reaches you (no mail marked, moved or hidden, no call, no do-not-disturb, no pause), and it stops by itself if you close that project.
3. **It previews it** (`preview_rule`): what the rule would do to the things the agent may see. The full report, everything included, waits for you on the Rules page.
4. **You read it on the Rules page.** Its row is off. Its card says the rule in one sentence, the same sentence the status line will say, and **What it would have done in the last 30 days**: which messages, and what it would have done with each.
5. **You turn it on, or you leave it.** The switch **This rule is on** is yours: no agent can turn a rule on, and none can change or turn off a rule you wrote.
6. **Afterwards**, each thing the rule does is said once in the status line, with **Undo**; its card keeps its last five acts. [Rules](rules.md)

Two limits, on purpose. An agent cannot make a model of task, nor write a rule over all your mail or one that files messages into a project: those you make yourself on the Rules page, starting from a preset if you like (**Start from a preset**, at the foot of a new rule's card). [Making a rule](rules.md#making-a-rule), [What an agent can prepare](ai-agent.md#what-an-agent-can-prepare)

Other sentences that make good rules, each within one of your projects:

- "When an appointment of my Association project is over, make a task from my model *Send the minutes*."
- "When a supply of my Workshop project runs low, make a task from my model *Order from the supplier*."
- "When a task of my Housing project is done, tell me quietly."

## Days that keep their shape {#predictable-days}

- **Now** shows one step, why it comes now, and the one after it. When steps are equal, Sioul picks one and says so; the others wait folded under **Other choices**. [Now](tasks.md#now)
- **The day** lays out today by your hours: your appointments at their times, your meals, the steps placed in the hours meant for them. When something changes what today holds, a line above the day says why, in words. [The day](tasks.md#the-day)
- **Transitions are said ahead**: two minutes before a focus session ends, "Two minutes left: time to find a stopping point."; a routine says its next step before it comes; an appointment's **Before**, the time to get ready and get there, is kept free in the plan. [Getting there and back](going-further.md#getting-there-and-back)
- **Where you stopped**: one line, left when something interrupts you, shown again when you come back. [Starting, and stopping](tasks.md#starting-and-stopping)
- **A harder day holds less**: **Haze** or **Fog**, at the top of the Tasks page, said by you, never guessed. **Even days**, in the Tasks ⚙, spreads the week so that each day holds about the same, if full days and empty ones are hard. [How is today?](tasks.md#how-is-today), [Even days](health.md#even-days)
- **A meeting with others is never moved by an agent**, and nothing an agent changes happens out of sight: each change is said in the window, with **Undo**.

## Writing instead of calling {#writing-instead-of-calling}

- A call that may not reach you now is declined plainly and goes to your voicemail; the Porch says afterwards who called, with **Text back**. Sioul never answers a call and never listens to one. [Afterwards, on the Porch](calls.md#afterwards-on-the-porch)
- An agent can draft the message you would rather write than say: "Draft a reply to the landlord's message: the radiator is still cold, Thursday morning suits me for a visit. Short and plain. Don't send it." The draft waits in Drafts; you read it, change what you like, and send it from the window, or delete it. No agent sends anything.

## A day with Sioul {#a-day-with-sioul}

Elio, invented, lives in the invented town of Exempleville. Work from 09:00 to 17:00; admin on Mondays and Thursdays from 10:00 to 11:30, set the same each week. **Quieter** as the start of what reaches them.

- **07:30.** The Porch says what now is for and until when, shows only the mail of the people Elio lets through at that hour, and no count of the rest.
- **09:40**, a Thursday. A number nobody knows calls; the phone does not ring, and the call goes to voicemail.
- **10:00**, admin time. The Porch opens: "Admin time until 11:30: offices, bills, letters." Monday's rent notice is in Housing, and the rule Elio turned on last month made "Pay the rent", said once in the status line on Monday. **Now** gives it, with its reason. The call of 09:40 waits on the Porch as one line, with **Text back**.
- **10:20.** The landlord asked for a date to look at the radiator. Elio asks the agent for a short draft, changes one word, and sends it from the window.
- **11:30.** The admin time ends, and work's hours go on until 17:00; what is left of the admin keeps its place in the plan, for Monday.
- **15:10.** An open-plan afternoon is too much. **Pause**: one press, nothing asked, a few lines on the screen. **Come back**, half an hour later: "You are back. Nothing was lost." The rest of the day is lighter, as Elio chose in the settings.
- **Evening.** Only the people Elio chose reach them; do-not-disturb comes on by itself at night.

## What Sioul will not do for you {#what-sioul-will-not-do}

- Diagnose, treat or change you, or ask whether you are autistic.
- Turn on a rule an agent wrote, or let an agent's rule change what reaches you.
- Answer or listen to a call, or ring for a stranger at a time you did not allow.
- Put a badge, a count or red on new mail. New mail comes without a sound, but for the people you put in Always through.
- Guess how you are from what you do: how today is, and what reaches you, are yours to say.
- Send mail or texts, pay or sign: an agent drafts, and you send.

## Not there yet {#not-there-yet}

- **An agent on a phone or a tablet**: agents connect to Sioul on a computer only.
- **A model of task, or a rule over all mail, written by an agent**: you make them on the Rules page.
- **Tried with autistic people**: no trial with the people this page is meant for has been run, nor with assistive technologies on the Rules page ([Accessibility](rules.md#accessibility)). The research supports the design, not yet its outcome.

## Why it works this way {#why-it-works-this-way}

- **Predictability, clarity, few decisions.** NICE asks professionals to take into account the "increased propensity for elevated anxiety about decision-making in autistic people" and the "importance of predictability, clarity, structure and routine" (NICE CG142, updated 2021); intolerance of uncertainty goes with anxiety in autism (Jenkinson, Milne & Thompson 2020). So days keep their hours, each item says what comes next, and **Now** picks rather than asks.
- **Rules made explicit, then seen.** NICE asks for "making rules explicit and explaining their context" and for plain English without "ambiguity and hypothetical situations" (CG142, 1.6.3). An AI's advice can be questionable even when people prefer it (Jang et al. 2024). So an agent's rule is one plain sentence, shown with what it would have done, and turned on by you alone.
- **Automation where executive function is spent.** Tests of executive function show a moderate difference on average in autism, across its domains and across ages (Demetriou et al. 2018); autistic inertia makes acting on an intention hard (Buckle et al. 2021). France's HAS counts administrative procedures among the daily autonomy to assess with autistic adults (HAS 2017). So what repeats is done by a rule, and what is left is one step.
- **A calm setting, and control over it.** NICE names noise, light and "low-arousal colours" among what to adapt (CG142, 1.1.8), and the HAS the risk of sensory overload (HAS 2017); autistic adults describe control as central to their sensory experience (MacLennan, O'Brien & Tavassoli 2022). So new mail comes without a sound but from the people you always let through, with no badge and no red; sites' colours can be calmer; and what reaches you is set by you.
- **Transitions prepared ahead.** The HAS asks to prepare usual transitions with the autistic adult beforehand, with schedules and visual aids (HAS 2017). So a routine says its next step before it comes, and a session warns two minutes before it ends.
- **Writing before calls.** Most autistic adults avoid the phone, and many find booking an appointment by phone hard (Doherty et al. 2022); for services they rank e-mail first and the phone last (Howard & Sedgewick 2021). So calls nobody expects are screened, and **Text back** comes first.
- **Less in a hard moment.** Autistic burnout is eased by reduced expectations (Raymaker et al. 2020); in overwhelm, less is shown and nothing is asked (finding 32). So the pause asks nothing, and a hard day holds less.
- **The words on this page.** Autistic adults in the UK, the US and across English-speaking countries mostly endorse "autistic" and "autistic person" (Kenny et al. 2016; Taboas, Doepke & Zimmerman 2023; Keating et al. 2023), French-speaking autistic adults « personne autiste » (Geelhand et al. 2023), and the Autistic Self Advocacy Network uses identity-first language. The same studies find no single term everyone accepts, and ask to respect each person's preference.

No study has tested rules written by an AI agent for an autistic person, nor Sioul itself: the steps from these findings to the design are Sioul's own. More in [what the research says](../dev/research.md), findings 5, 6, 10, 12, 14, 19, 29, 32, 34, 95 and 97.
