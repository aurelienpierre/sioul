---
description: Health in Sioul - meals, rest and sleep kept free before any work and changed for one day in a tap, medicines reminded quietly on the device you use and again until you answer, taken with a meal when they must be, their boxes counted, never "not taken" when Sioul cannot know, prescriptions and their errands, even days for an illness that limits energy; no score, nothing in red, nothing about food.
---

# Health

## In short {#in-short}

Health keeps your day's needs first. Your meals, rests and nights are set once and kept free: Sioul plans your work around them, and a day that differs is changed in a tap. Your medicines are reminded quietly, on the device you are using, and again every quarter of an hour until you answer; a take can follow a meal, and a medicine's boxes can be counted, so that Sioul says how many doses are left. A dose marked on one of your devices is known on the others, and when Sioul cannot know, it says so rather than "not taken". Nothing about food, weight or what was missed is asked or kept: no score, no streak, nothing turns red. Sioul keeps time and reminds you; it gives no medical advice and makes no health claim.

<figure markdown="span">
  [![The Health page: "Today" and its date between two arrows; "The week, in the agenda", its ? and the page's settings. The day as a list: each meal with its times and "eating from…", two doses "Taken at 07:41" and "Taken at 12:44", the next one with Taken, dinner and the night with "15 min later" and a menu; then "Add a meal or a rest…" and, in a warm ink, a line saying these doses are known to this device only, and what sharing them changes. Under it, Medicines, with Add a medicine, each with its dose, its times and Edit, then Show to a doctor or pharmacist; then Prescriptions, with Add a prescription.](../assets/screens/health.png){ loading=lazy }](../assets/screens/health.png "Open the picture at full size")
  <figcaption>The day at a glance, as a list.</figcaption>
</figure>

## Protected by default {#what-is-protected}

- **On your devices only.** Your medicines, doses, meals and nights stay on your devices, in files that only you can read there. There is no server of Sioul's.
- **Sealed between your devices.** Your devices exchange doses only through a folder your own sync app carries, sealed: the folder and its server can read nothing of it ([Sharing](sharing.md)).
- **One first reminder, from one device.** Only the device you are using gives a dose's first reminder; a reminder said again says that it is one, with the hour of the first, so a dose is never announced twice as new; and when Sioul cannot know whether a dose was taken on another device, it says so rather than "not taken", because a dose taken twice can harm.
- **A medicine's box is read on your device.** Its code is never sent to a website: the name of a box sold in France comes from a list kept on your device. Its batch and serial number stay with your health.
- **Discreet on a lock screen.** A notice about a meal or a rest shows only its name and its time, so that it can be read on a lock screen or a shared desk.
- **Out of the recent apps.** On a phone with Android 13 or later, while this page, a dose's question, a prescription's date or a pharmacy or renewal errand is open, the list of recent apps shows Sioul's icon and name instead of the page. Older Android versions show the page there: their only way to hide it would also stop your own screenshots.
- **An AI agent reads it only if you open it.** **Your own health** in Settings ▸ AI agents decides whether an agent you connect reads this page and the pharmacy and renewal errands ([What an AI agent sees](#what-an-ai-agent-sees)). Whether a dose was taken is never given.
- **The errands are tasks.** The pharmacy and doctor errands go to your task list, and their titles name the medicine: they are kept wherever that list is. Choose a list kept on this device if you would rather they stay here.

## The day, and the week {#the-day-and-the-week}

The page opens on today: **‹ Today, Monday 5 October ›**, a day at a time with the arrows (a week back at most: past days are shown as they were), **Today** to come back.

The day is a list: your meals, naps and night, and your doses, in time order, each with its times, how that day has it, and what changes it; a tap on a meal, a nap or the night also opens its card, with what changes it that day, as in the [agenda](agenda.md). Then come your [medicines](#medicines) and [prescriptions](#prescriptions): under the list, or in a column of their own on a wide screen. The same day drawn in time, among your appointments and the plan's steps, is the agenda's [Day](agenda.md#day-and-week); **The week, in the agenda** opens its Week, where a day that is going to differ (a lunch out, no nap, a late night) is fixed ahead the same way.

**After midnight, tonight is still tonight.** Until you wake, today's list shows first the night going on, begun the evening before, said "going on, since yesterday evening": changing it changes that night, its waking and that morning's alarm included. This evening's night stays at its place, said "this evening", since both read the same times. The night's notice (**Options…**) and the agenda's What comes mean the night going on too.

**Change a day**, that day only, without a question: **15 min later** (as often as you like), **Move to…** another time, **Change its times…** (from, to; for a meal the minutes to get it ready, for a nap the minutes to come back, for the night bedtime and waking), **Not today** (no notice that day, but its time stays free of tasks; **Today after all** takes it back), **Back to usual**, and **Remove from today**: its time goes back to your tasks, and the row stays, quiet, with **Put back**. **Add a meal or a rest…** adds one for that day alone. A meal or a nap of today that has not begun yet also has **Had it…** in its card: its block moves to when it was, and no notice comes for it any more ([Agenda](agenda.md#had-it)). The night and a nap also have a switch for their alarm, that one alone ([The wake-up alarm](#the-wake-up-alarm)). Your usual meals, naps and night never change from here: they are in [Settings ▸ Hours](settings.md#hours). Your other devices get these changes too, when you share with them.

**Move it by hand** in the agenda's Day or Week: drag a meal, a nap or the night to another time on its day; it keeps its length. Drag its bottom edge to change how long a meal or a nap lasts; the night's top edge is bedtime, its bottom edge waking. While you drag, its new times show above it, by five minutes. Let go: it is that day's change, as **Move to…** makes it, and **Undo** waits ten seconds in the status line, and puts back only what the drag changed; let go where it was, and nothing changes. Past days and what is already over stay as they are (the night going on, after midnight, still moves); a meal stays on its own day. With a mouse, press and drag; on a touch screen, hold it until it lifts, then slide it (a plain swipe scrolls; held and let go without moving, it opens its menu). On a phone, the agenda's Day has hours tall enough for a finger.

The menus (**Move to…**, **Change its times…**) do the same from the keyboard.

If doses were due while Sioul was closed, the question about them comes above the day.

## Medicines {#medicines}

On the page, after the day (under its list, or beside it on a wide screen), **Add a medicine**: its **Brand name, or your word** for it, which reminders say; if you like, its **Generic name (INN)**, the molecule ("levothyroxine"), and its **Strength** ("75 µg", "500 mg per tablet"), which a doctor or a pharmacist reads; its **Dose** for each take ("1 tablet"); and **When**:

- **At set times each day**: its **Takes**, one row each, with the hour and the minute picked from short lists (Tab and the arrow keys reach them too). **Add a take** adds a row; the button at the end of a row takes it out. A take has its own amount only when it differs from the dose: for one tablet at 08:00 and two at 20:00, write "1 tablet" as the dose and "2 tablets" in the 20:00 row;
- **Every few days**, at a time, from a day: "every other day at 08:00";
- **Every few hours**, from a time: "every 6 hours, from 18:30".

Then **Until** a day, or for as long as it goes; **Taken since**, if you know when it started; the **Prescription** it comes from; **Paused for now**.

Three more settings are in the same form: **Remind again**, how often a dose you have not answered is reminded ([Reminded again](#reminded-again)); **Needs a prescription to be bought**, which follows the prescription you chose unless you change it, for a medicine prescribed but sold freely, or one bought on a prescription Sioul does not hold; and, for a medicine bought without prescription, **Keep ahead**, the days of it you want at home beyond the week Sioul already counts ([Prescriptions](#prescriptions)).

Each medicine is then listed there with its name, generic name and strength ("Thyrolan — levothyroxine 75 µg"), its dose and its times ("07:30", "12:30 · 20:00"), or each take with its own amount when they differ ("08:00 · 1 tablet, 20:00 · 2 tablets"), and until when; one paused, or past its last day, a little quieter. **Edit** opens its form again, where **Take it out** removes it after one question. Whether today's doses were taken is said in the day's list, not here. Each dose says its take's amount wherever it shows: the day's list, its reminder, the Porch, your phone's home screen; those keep the short name.

When you keep its boxes ([Its boxes](#its-boxes)), a line under the medicine says what is left: "42 tablets · 42 doses · until 14 February". Press it to open the boxes' card.

### With a meal {#with-a-meal}

A take can follow one of your meals instead of the clock. In the take's row, choose **Before a meal**, **With a meal** or **After a meal** rather than **At a set time**, then the meal, and for before or after, the minutes: before, so many minutes before you start eating (30 unless you change it); after, so many minutes after the meal ends. Sioul gives no advice on how to take a medicine: copy what its leaflet or your prescription says.

The dose then comes when the meal does, as that day has it:

- a meal moved, later or earlier, moves its dose with it;
- **I'm eating** brings a dose before or with the meal at once; a dose after the meal comes when the meal ends, or when you say **I've finished**;
- a meal started much earlier than usual, nearer to the meal before it than to its own time, keeps its dose at the meal's usual time: **I'm eating** pressed a second time for the same lunch starts dinner, and dinner's medicine still comes in the evening;
- a meal skipped that day (**Not today**, or a day it is not kept) leaves the dose at the meal's usual time: a medicine is taken whether or not you eat, and the line says "Lunch not today";
- a meal removed from your settings leaves the dose at the time written in the row, and the form says the take is tied to a meal that is no longer there.

The row keeps a clock time, "else at 12:30": it is when the dose comes on a device that does not have this version yet. A take whose time falls after midnight (00:45, two hours after dinner) follows the dinner of the evening before. Two takes of one medicine cannot follow the same meal the same way. A medicine taken every few hours follows its last take, never a meal.

With two devices, a meal moved on your computer reaches your phone at their next exchange. If Sioul was stopped on the phone meanwhile and the meal moved earlier, the phone reminds you at the old time.

### Its boxes {#its-boxes}

Sioul can count a medicine's boxes, to say how many doses are left and when to go to the pharmacy. **Read a box**, beside **Add a medicine**, reads the code on the box. The first time, Sioul asks **This box is:** choose the medicine, or **Another medicine** and type its name. The boxes are then a card of your [Supplies](supplies.md#a-medicines-boxes), kept with your health: there you say how many a box holds, add each box, say that one was already started, and count again whenever the number is wrong.

From then on:

- each dose takes what its take uses out of the stock when it falls due (two for "2 tablets"), and gives it back if you say **Not taken**. A medicine taken every few hours goes down only when you mark a dose **Taken**. The Rules page has its switch ([Rules](rules.md#presets)). Counting only the doses you mark is not a choice of the window yet: it is a line of `config.toml` ([For technical readers](#for-technical-readers));
- the medicine's line and its boxes' card say what is left, the doses that covers and until which day; a dose's card says "41 left.";
- the pharmacy errand follows the stock ([Prescriptions](#prescriptions)).

No colour and no countdown: when the count reaches nothing while doses go on, the line says "to count again", nothing more. What is counted is what was planned, not what you swallowed: when it drifts, **Count again…** puts it right. A box past its date is no longer taken from while another holds something, and a new box entered after the count ran out starts from what it holds, less the takes you marked **Taken** in the meantime: those came out of it. When Sioul cannot tell what one take uses (an amount written "2 cp" for a supply counted in tablets), the line asks you to say it in **Per take** instead of guessing the doses left. Changing a medicine's amount or its times, pausing it, or travelling to another time zone never counts the days past again: the new amount counts from the next dose, and the days of a pause take nothing out. If you fill a pill organiser for the week and keep that as a task that uses the same supply, the tablets are counted twice: use one or the other.

### Show to a doctor or pharmacist {#show-to-a-doctor-or-pharmacist}

At the pharmacy or with a doctor, **Show to a doctor or pharmacist**, under your medicines, fills the screen with all those you take now; on a prescription, with its medicines. Large type, to read at arm's length, one medicine a block: its generic name and strength first, then the name on the box, each take with its time and amount, how long you have taken it, who prescribed it. It is read-only: one button, **Close**, and Back closes it too, so nothing changes if someone taps it.

### Today {#today}

Each dose of the day, in the day's list with **Taken**, and in the agenda's Day as a mark. A dose taken says when; one click takes it back. A dose not marked is simply not marked. Another day shows its doses plainly: no record of the past.

**From the agenda**, without coming here: one press on a dose in the Day, the Week, What comes or Tasks ▸ The day opens [its card](agenda.md#a-dose-s-card), with the medicine, its amount and its time, what is known of it as this page says it, **Taken** in one press, then **Undo**, and **Open in Health**.

**Taken late**: more than half an hour past its time, **Taken…** asks when you took it (now, unless you change it), or lets you say it was not taken.

**Two kinds of medicines.** Those taken at set times of the day keep their times. Those taken every few hours keep the hours between two doses, which the body needs to clear one before the next: each dose you mark, on time, early or late, sets the next one that many hours after it. Taking the mark back puts the doses back, unless you were reminded of a later dose since: you may have taken that one, so it stays open and the next one is counted from it. An older dose you mark late never moves a dose you were already reminded of. Change the hours, and the next dose comes that many hours after the last one you took; if that time is past, it is due now, and Sioul reminds you at once. A dose you were reminded of and have not marked stays open, and the next one is counted from it, since you may have taken it.

### Reminders {#reminders}

On a computer, one notification per dose, within half an hour of its time, without sound, with **Taken** (on Windows and macOS the notification has no button: mark the dose on this page). That is the first reminder: a dose you do not answer is reminded again ([below](#reminded-again)). Reminders come in quiet time too: they are yours. They come while you sleep as well, since you set their times; to keep them silent then, add an exception in Settings ▸ [What reaches you](notifications.md#doses): **What**, Doses; **When it reaches you**, your own times, **Later** at Sleep. Each then comes when you wake, and so does the question on doses due while Sioul was closed. Sioul never silences a dose without that choice.

**On a phone**, Android stops apps it does not show, so Sioul gives each dose of the next two days, ahead, to Android's alarm clock. At the dose's time the phone wakes Sioul for a moment, even when it was stopped: Sioul first reads what your other devices marked, on your Nextcloud itself where the sharing folder is found there, else asking your sync app to look now when it can; then it reminds you, or says nothing if the dose was marked elsewhere, or says **Check first** when it cannot tell. **Taken** marks it from the notification; more than half an hour late, a tap opens Sioul to ask when you took it. Tapping the notification opens the dose in Sioul and leaves the notification there: it goes once the dose is marked, anywhere, or twelve hours after it shows. These reminders come through Android's "Doses" channel, with the phone's usual notification sound unless you change it in Android's settings. If Android does not let Sioul set exact alarms (Settings ▸ Apps ▸ Sioul ▸ Alarms & reminders), reminders can come late, up to an hour, and this page says so.

If Sioul was closed at the time, a dose of the last twelve hours that was neither marked nor reminded is asked about on the Porch at the next start, and on this page: with **Taken…** (when you took it) and **Not taken**. It is a question about the past, never a reminder to take one now. It never comes for a dose the medicine did not have then: one due before you added it, while it was paused, or at a time you have just set.

**One plain reminder; every other says "Check first".** A dose's reminder comes plainly only from the device that knows it is the first: your computer at the dose's time (or when you wake, or come back from a pause), once your phone has said it saw that computer open; or your phone's alarm once your other devices have said they did not remind you of it. Every other reminder of the same dose, on any device, begins with **Check first** and says why: you may have been reminded already, or taken it without marking it. Two phones, a phone switched off, a computer stuck for a while, Sioul started again just before a dose: at most one more **Check first**, never a second plain reminder, but for these few cases:

- a computer opened without network that has never seen your phone in the shared folder takes itself as alone, and both remind you plainly; the same with two computers and no phone, one of them opened offline;
- a computer that stays on while it cannot reach the sharing either way (its network or the server down), said off on your phone within the two hours after it lost touch;
- a phone you forgot on a computer while it still rings;
- a computer you say is off on your phone while it in fact runs (it hears your phone but cannot send), less time before a dose than your phone's news takes to reach it: until that news comes, it may remind you plainly too, whatever the clocks;
- quitting Sioul on the computer in the very minute of a dose.

**When a computer's reminder may not have reached you.** Sioul never counts a reminder it does not know appeared, and never reminds you of a dose twice without saying so:

- the computer's notification showed: that is the reminder; your phone stays silent once it knows;
- a computer opened just before the dose (or woken from sleep), before every phone of yours could say it saw it open: it keeps quiet until your phone's alarm has rung, then reminds you beginning with **Check first**, saying that your phone may have reminded you too; the same while any phone in your shared folder has not said so, even one silent for days or that a device of yours counts as off (only a phone you forgot on that computer, or that stopped sharing, is not asked);
- it surely did not show (that computer's notifications were not working): the computer tries again for a few minutes, each time beginning with **Check first**; with a phone sharing your doses, it then keeps quiet until the phone's alarm has rung, ten minutes after the dose's time, and the phone reminds you plainly if the computer said it showed nothing, else beginning with **Check first**; after that, if nothing was marked or reminded anywhere, the computer tries again, beginning with **Check first**, until half an hour after the dose; asked about later, "Due while Sioul ran, but their reminder could not be shown";
- it may have shown (the desktop did not answer in time): should the desktop say later that it showed, that is the reminder, its words turned into **Check first** ("was not confirmed in time"), its **Taken** still working, once; your phone reminds you ten minutes after the dose's time, beginning with **Check first**: "desk may have shown its reminder at 08:00. Check before taking it."; asked about later, it says "their reminder may not have been shown";
- with two phones (a new one and the old one, or a tablet), each phone's alarm begins with **Check first**: the other may have reminded you too. A tablet rings the doses as a phone does, since Android rings them, but Sioul names it by its name, as a computer, never "the phone", so the phone beside it is still "the phone"; set it to phone in Settings ▸ Devices, **What this device is**, and it is the phone again;
- a notification still on the screen goes away once the dose is marked on another device.

What this costs: a phone that never gives its word (an older Sioul, a phone dead or flat, a tablet rarely opened, the entry of an old phone) makes each dose come from the computer fifteen minutes after its time, beginning with **Check first**, until you forget that phone in Settings ▸ Devices, on its card (offered once it is silent a week, or said off); a phone whose news comes only through a sync app (Sioul's own pull off) begins every alarm with **Check first** while a computer shares your doses; and a computer that has not heard from your phone for two hours is not the first either: your phone reminds you of the dose plainly, ten minutes after its time, and the computer, quiet until then, says nothing once it knows, or else reminds you a quarter of an hour after the dose's time, beginning with **Check first**; with the computer offline, both begin with **Check first**. That happens after an hour or so without network on either side before a dose, at most doses when Sioul does not keep your devices in step in the background on the phone, and most nights when only a sync app carries the phone's files, unless Android's battery optimisation is off for that app.

**On the Porch** too, each dose of the day not marked yet waits from its time on, whether its notification reached you or not: its time, its name and **Taken** (more than half an hour late, **Taken…** asks when you took it). It shows whatever your hours, and stays until you mark it, the day ends or twelve hours have passed; while you sleep with doses kept silent, it waits for your waking.

### Reminded again {#reminded-again}

A reminder can reach you when you cannot take the dose: in a meeting, on the road, hands full. So a dose reminded and not answered is reminded again, every 15 minutes, until you answer.

- **It says what it is**: "08:00 · Reminded at 08:00, not marked yet." Never the words of a first reminder; and when another of your devices may hold your answer, it begins with **Check first**, as any reminder does. It takes the place of the one before: one notification per dose, never a pile.
- **It stops** when you mark the dose **Taken** or say **Not taken**, on any device; when the next dose of the same medicine falls due; or twelve hours after the dose's time. When you say late that you took an earlier dose of a medicine taken every few hours, the next dose, already reminded, waits until its hours have passed: Sioul reminds you of it again then, even with **Never** or **Only once**. To say **Not taken**, tap the notification: the dose's question has it.
- **It never sounds while you sleep**, a night or a nap, whatever you chose for doses during sleep: that choice is about the first reminder, and a repeat waits until you wake. It waits through a pause that holds doses too.
- **Where**: on the computer you are using and on your phone, both, on the same clock, so that it reaches you when you have left the desk. On the phone, with the phone's sound each time. Answer on one, and the other stops at its next repeat; on a phone the notification can stay until then, a quarter of an hour, or half an hour with repeats every 30 minutes.
- **How often**: in the page's ⚙, **Remind a dose not marked**: 15 min, 30 min or Never, for every medicine; in a medicine's form, **Remind again**: Every 15 min, Every 30 min, Only once, or As the others. There is no "Later" button: choose 30 minutes for a medicine you often take late.

What it cannot do: on a computer whose notifications do not work, the first reminder never showed, so nothing is repeated there; the dose waits on the Porch, and your phone reminds you. A device with an older Sioul repeats nothing. And until all your devices have this version, each keeps these settings for itself; a medicine's form says so: "These settings have not joined your other devices yet."

### On several devices {#on-several-computers}

Only the device you are using gives a dose's first reminder; a reminder said again comes from the computer you are using and from your phone ([Reminded again](#reminded-again)). A dose marked taken on one goes to the others at once. For that, share between your devices ([Sharing](sharing.md)); without it, the page says the doses are known to this device only.

**When Sioul can't tell.** A dose taken twice can harm, so Sioul never says a dose was not taken unless it knows. Your devices exchange through a folder another program syncs, sometimes late: a phone's sync can bring files only every half hour. When another of your devices has not shared since the dose was due, or not lately, Sioul says so under the dose, on the Porch and on this page, naming it: "Sioul can't tell whether it was taken: the phone was in use and last shared at 07:45. Check before taking it." The same when part of what a device wrote could not be read, or this device's own record of doses could not be read. And, for a minute or two after the dose, when a device closed before it could have been picked up right then to mark it, its news slow to come: Sioul measures how late that device's news usually comes when it opens, and waits that long, plus two minutes for clocks. A reminder in that case first waits up to ten minutes for news, then comes titled **Check first**. Look at the other device, or at your pill box, before taking the dose. How each device knows: [below](#for-technical-readers).

The doubt goes by itself as soon as that device shares again, or closes properly. If the device is off (a flat battery, a laptop that stopped without closing), say so: **This device is off**, under the doubt. Sioul then leaves it aside until it starts again, and says so on this page; it never takes that as an answer: the dose stays yours to mark. Say it only of a device really off: said of a computer that still runs but no longer reaches the sharing, it may remind you of the dose plainly at the same time as your phone, for the two hours after it lost touch, or, while it still hears your phone, until your phone's news reaches it. A device silent for a week no longer counts either. [Settings ▸ Devices](sharing.md#your-devices) lists your devices, how each one is, and when it last shared.

**Answered differently on two devices.** Each dose that falls due is a record your devices share: not taken yet, until one of them captures your answer. If two devices captured different answers (taken on the phone, not taken here), both are kept and both said, never one picked for you: "Marked taken on the phone at 08:02, skipped here at 08:10. Check which is right before taking it." Choose with **Taken** or **Not taken**.

## Meals, rest and sleep {#meals-rest-and-sleep}

Times kept free, set before any work: Sioul plans no task in them, and plans the rest of the day around them.

Set once in [Settings ▸ Hours](settings.md#hours), under **Meals, rest and sleep**, since every page follows them (the card of a meal, a nap or the night has **Your usual meals and naps…**, which opens them there), then changed for a day on this page (above, "Change a day"). Each of the three is kept only once you tick it:

- **Meals**: three to begin with (breakfast, lunch, dinner), each at the time you choose, with the minutes it takes to get it ready and to eat. **Add a meal or a snack** for more. If two meals are planned more than four hours apart, it is said there, quietly.
- **Naps**: one to begin with: when, how long, and a few minutes to come back after it. **Add a nap** for more.
- **The night**: bedtime, waking, and the time to wind down before bed.

Name each meal and each nap as you like, and choose its weekdays; the night is every day. Turn the notices of any of them off if you would rather not have them: it stays kept free. Under them, **Notice before, in minutes** sets how long before each one its first notice comes, and **“Later” moves it by, in minutes** how far **15 min later** moves one: a quarter of an hour each, unless you change it.

A meal that would fall in an event moves after it by itself, on that day, with the time to come back from it (the event's **After**); not one whose time you set for that day.

**Notices**: two at most for each, each once. First, a quarter of an hour before (you choose), "No new big task" with its name and time, so you do not start something you would have to leave. Then one at the time. On Linux and on a phone, each has **Options…**: later (pressed once a meal or a rest is over, it starts again within five minutes, as long as it was: not had, it is still needed), at another time, not today, and one line on where you stopped, shown again when you are back; on a Mac and on Windows the notification has no button: a click on it brings Sioul forward (on Windows, opens the same question), and the same moves are on the page's day. On a phone they come only while you are not at one of your computers (the computer you are at tells them); "Time to move" never comes on a phone. Moving a meal never brings more notices. Nothing during a meeting, nothing in a pause or in Free time unless you change it ([What reaches you](notifications.md#sioul-s-own)), nothing for one not today, nothing when one passes. A notice shows only a name and a time.

**While you sleep**, from winding down to waking and during a nap, almost nothing disturbs: no notification but doses (above, "Reminders"), an event's alarm that falls then, and the calls and messages of your Always through people ([What reaches you](notifications.md#what-comes-through-anyway)). The night's own notice comes at its start; when sleep turns do-not-disturb on (What reaches you ▸ Do not disturb comes on by itself ▸ **While I sleep**), a minute before it, as a nap's does, so that the do-not-disturb it begins does not hold it: it is something to know, which never passes do-not-disturb ([What reaches you](notifications.md#to-know-or-to-do)). Without a night set, nothing keeps notifications away at night: the Porch asks for it in a card. See [Hours](hours.md#sleep). On an Android phone, the night can also end with an alarm: [The wake-up alarm](#the-wake-up-alarm).

Nothing about what you eat or how you sleep is asked or recorded: no counts, no history. Why it works this way, and what the research behind it can and cannot say: [below](#why-it-works-this-way).

### I'm eating now {#im-eating-now}

When you eat at another time than planned, say **I'm eating** in the card **Now**, behind the status line's door (the line says which meal and until when; ⇕ beside it chooses another; on a computer, **I'm eating now** is also in the menu of Sioul's icon in the tray). The meal nearest in time starts now, for its usual length, whatever the clock says: after its time, once it is over, or after you said **Not today** or removed it. It takes that meal's place that day: a late lunch moves that day's lunch, and never adds a second one. Then:

- now is the meal: what reaches you follows the meal's row ([What reaches you](notifications.md#sioul-s-own)), even over **Free time** or **I'm working** said before it, which come back after it: a meal fits inside what you said ([What comes first](pauses.md#what-comes-first)); while it lasts, the line ends with **I've finished**, its ⇕ offers the other meal instead, and **I'm working** is not offered;
- the plan lays the rest of the day's steps after it;
- no notice comes for that meal any more;
- your other devices know it too, when you share with them.

While it goes on, the button reads **I've finished**: press it to end the meal early. **Dinner instead** (the nearest other meal, named) changes which meal it is in one press, and puts back the one started a moment ago; a right click or a long press on the button lists the day's meals. Each press is said with **Undo**. On this page the meal then says "started now, by your choice". Sioul records nothing more than that day's time of the meal.

### Going to bed, getting up, a nap {#going-to-bed-getting-up}

The night and naps are said the same way. In the card **Now**, **I'm sleeping** is always offered beside **I'm eating**: a nap by day, the night in the evening, the other in its ⇕ ("nap, until 14:30", "night, until 7:00"), at any hour, a nap taken out of the day included. Lit, while the night or a nap goes on, it ends with **I'm getting up**, and its ⇕ has **Undo** for one said by mistake. At a meal's or a nap's time, its ⇕ offers **Later** and **Not today**. Each is said with **Undo** in the status line.

Nothing said, nothing changes: the night and the meals keep the times you set. Once said, the night is the one you live: sleep and its silence begin when you go to bed and end when you get up. Gone to bed late and said nothing in the morning, the night ends at the usual length after your bedtime, never later than an alarm that rings that morning nor than your first appointment. The alarm itself never moves by what you say; after **I'm getting up**, it does not ring that morning.

The day follows. The first meal comes at its usual distance after you get up; a nap at its usual distance after the meal before it ends; a meal taken later moves the next one by as much, that one alone, and a meal moved too close to the next one is taken out of that day, with **Put back** on its line. Meals and naps go around your appointments, and never into the night. When the last meal of the day has no room left, Sioul asks you once, before its time: **Not today**, or **Options…**. Each of these three links is a row of the Rules page, with its own switch and its minutes. Your doses during sleep keep following the night as you set it, not as you said it.

On a phone, the same words come in the notification shade while a meal, a nap or the night is at its time or goes on: one quiet card, without sound, with its buttons (**I'm eating**, **Later**, **Not today**; **I've finished**, **Undo**; **I'm going to bed**; **I'm getting up**), pressed without opening Sioul. At a block's time this card takes the place of its notice.

### A gesture of the day {#a-gesture-of-the-day}

Some things come back every day and are not worth a task: brushing your teeth, a cream. In [Settings ▸ Hours](settings.md#hours), under the night, **Add a gesture of the day**, give it a name, and choose when it comes: after one of your meals, at waking, or before winding down.

At its moment, one quiet notice says its name, once. A line stays on the card **Now** until the night begins; **That's done** puts it away. If it is still there when it is time to wind down, the night's notice says its name too. Then nothing: no list to tick, no count, nothing kept of whether you did it.

It follows its meal: eat later, and it comes later. On a day without that meal, it comes an hour and a half before winding down, or as many minutes as you set.

### Sleep noted {#sleep-noted}

What you say of your nights and naps is noted: when you lay down and when you got up, nothing else. These are hours in bed, not hours slept, and Sioul never says how long you slept. Under the day's list, **Sleep noted…** opens them once one is there: a line per day, from noon to noon so that no night is cut, a bar from lying down to getting up, the times in words at the end. A time you did not say stays empty. Choose the period (two weeks, four weeks, three months); under it, a few plain lines: when you usually go to bed and get up, between which times, the usual time in bed, and the naps. A line opens its card, where you correct its two times or **Delete** it. **Show to a doctor** shows the diary over the whole window, in large type, with one sentence saying these are hours said, not measured sleep.

With a watch, its nights you said nothing of are offered under the lines: **Note it** keeps its times, marked “by your watch” and never counted among your hours in bed; **Leave it out** never offers that night again. Say that night, or correct both its times, and the line is yours.

The plan never reads this record. It goes to your own devices with your health, and nowhere else. **Note my nights and naps**, in this page's ⚙, turns it off; what is noted stays until you delete it.

### Your watch {#your-watch}

A Garmin watch's body battery comes in through the **Garmin** extension (Settings ▸ Extensions, Sioul 0.7.0 and later). It reads your watch by Garmin's own Personal API: you make a key on Garmin Connect's website, choose a year, and paste it with **Sign in…**. Sioul never sees your Garmin password, and the key stays in your device's keyring. Each device you give the key to reads the watch; the readings go to your other devices with your health.

On this page, today, one plain line says this morning's highest charge and what the night charged, with when it was read and when your watch last synced, then the span of your last mornings. Numbers only here: no grade, no colour, no goal.

When your night ends, a low morning in Garmin's own zones (25 or less) makes the day **Fog**, and a medium one (26 to 50) **Haze**, on the Tasks page, once a morning and only before noon, after a night your watch covered. A line under **How is today?** says so in words, never with the number; one tap on any weather undoes it, and once you chose the day's weather yourself, the watch changes nothing. No notification. The rule is **Your watch lightens the day** on the Rules page, where you can turn it off; with **Say it only**, the Tasks page only offers the weather. A task reminds you to renew the key a week before its year ends.

From the version after 0.7.0, once the Garmin extension hands it, Sioul also uses **the night your watch measured**: when you fell asleep, when you woke, and how long you slept. **What you say of a night always wins**: the watch only fills a silence, and only with a plausible night (between 2 and 14 hours, ended that morning).

- **The day starts when you really woke.** Nothing said of the night, the day starts at the waking your watch measured, and the first meal follows it. Only once your usual waking is past, and before noon: a watch that ends your night too early wakes nobody.
- **A short night is said.** Under 6 hours, or two of the last three nights under 6 hours 30, the Tasks page says so until noon, in words, and a tap on **Haze** keeps less for the day. Sioul sets nothing by itself.
- **Your watch's night is offered in Sleep noted**, for the last seven nights you said nothing of: **Note it**, or **Leave it out**.

The first two are rows of the Rules page, each with its switch. Sioul shows no sleep stages and no score.

## Before sleep {#before-sleep}

When the wind-down begins, the night's notice has **Day done, before sleep** beside **Options…**, as long as that day is not closed: as buttons on Linux and on a phone; on a Mac and on Windows the notification has no button, and a click on it brings Sioul forward (on Windows, opens the sheet). Pressed the next day, it opens nothing. On a phone it comes on time only with Android's "Alarms & reminders" allowed (Settings ▸ Devices, this phone's card): without it, it mostly does not come. In the evening, from three hours before the wind-down, the status line offers it too; and on this page, under today, **Day done, before sleep** in the evening and during the night.

It opens the same sheet as at the end of work, over the whole day: what you said of the morning, the end of work as you said it then, tomorrow's first step if one was named, and what the day asked and gave, in words only ("Thinking: heavy for you.", "Some time gave back."). Then how the day felt, its mix, and a note, each optional. **Day done, before sleep** keeps them; **Not now** changes nothing.

No number, no score, no colour. Under each day before, on this page, the words you said then and your notes. From the wind-down on, the status line offers nothing more.

## Prescriptions {#prescriptions}

On the page, under your medicines, **Add a prescription**: what it is for, who wrote it, until when it is valid, how many days the pharmacy gives at a time, when it was last fetched, and a note if you like; and **Its scanned paper**, one of your [Papers](papers.md) (those of Health first), if you scanned it. Each is then listed with who wrote it, the next visit to the pharmacy and the day to renew it by, in words ("pharmacy from Tuesday 27 October · renew by Thursday 4 February 2027"), and the medicines that come with it; **Open its paper** opens the scan, on a device where its file is (the choice of paper stays on the device where you made it); **Edit** opens it again.

Its medicines are in its form too, a row each: the name, the dose, and the takes, each with its time and its own amount when it differs, as in a medicine's own form. **Add a medicine** adds a row; a row left empty is not kept. The button at the end of a row takes the medicine out: one added there goes at once; one saved before says that it goes when you save, with no more reminders for it, and **Keep it** puts it back. A medicine taken every few days or hours shows when, in words; its own form changes that. A medicine made there is like any other: listed on the page, reminded, its doses in the day. If something cannot be saved (a row without a name, two takes at one time), the form says which medicine, and nothing changes.

Then Sioul makes the errands, once each:

- two days before the medicines run out, a task "Pharmacy: …";
- two weeks before the prescription ends, a task "Doctor: renew the prescription for …".

When you keep a medicine's boxes ([Its boxes](#its-boxes)), the pharmacy errand follows what is left instead of the calendar:

- **a medicine bought without prescription**: "Pharmacy: Magnesium", a week before the stock ends, plus the days you set in **Keep ahead**; its note says your usual order ("3 boxes"). It can be bought at any time and in bulk, so there is no date to respect and no renewal;
- **a medicine that needs its prescription**: "Pharmacy: …" a week before the stock ends, if the prescription is still valid that day; if it has ended, or ends before the stock does, the task is the renewal instead, the same one as above, never a second;
- several medicines of one prescription running low in the same week make one errand, and its note lists them;
- a stock "to count again" goes back to the two days above, and a medicine paused has no pharmacy errand.

**Expired medicines** go back to a pharmacy too. The day after a box's expiry date, if it still holds something, Sioul makes one task, "Take expired medicines back to a pharmacy", with a line for each box. Another box that expires adds its line to the same task. It has no date: nothing is late, and no notification comes. Once the task is done, its boxes are counted at zero, with **Undo** ([A medicine's boxes](supplies.md#a-medicines-boxes)).

A box you add never ticks the errand for you. Each of these errands has its switch on the Rules page ([Rules](rules.md#presets)). Their days (two weeks, two days, a week) are not set in the window yet: they are lines of `config.toml` ([For technical readers](#for-technical-readers)).

They go into the list you choose under **Errands go to**, in the page's settings (⚙), so that your phone has them. **Fetched today** counts the next visit from today. On the day one starts, a line on the page says so.

Only the errands Sioul makes are errands: Sioul marks each task it makes for a prescription, and remembers it. A task you tag "health" yourself, or title "Pharmacy: …", stays your own task: the agenda shows it by its own title, and rules and an AI agent treat it as any other task.

!!! note "Errands are tasks"
    The errands' titles name the medicine, and they go to your task list, on your calendar server when the list is there. Choose a list on this device only if you would rather keep them here.

## Moving {#moving}

**A pause to move**, every 45 minutes unless you change it in the page's settings (⚙): a quiet notification says it is time to move and stretch, even with the window hidden, only while you are at the computer (away, the minutes count again from your return); one at a time, gone after a few minutes ([What reaches you](notifications.md#to-know-or-to-do)); on Linux, its **Where I stopped…** leaves a line for when you are back. As usual it does not come while you sleep, in a pause or in Free time: the minutes count again when that time ends. During a focus session, the pause is offered, never imposed: **Pause now** pauses the session and lets you note in one line where you stopped; **Not now** goes on, and asks again later. If you miss it, the session keeps counting. **Back to it** starts it again.

Sioul does not take moving to be good for everyone: the pause is yours to set, or to turn off in ⚙. With [even days](#even-days) on, Free time stops offering movement and exercise unless you ask for them; the pause to move stays as you set it.

## Chats {#chats}

**A limit a day on chats**, off unless you turn it on in the page's settings (⚙). Once the minutes you chose are used (counted while a chat is in front of you), the chats in [Sites](sites.md) are covered, muted and silent, for the time you chose. Then they come back by themselves, whatever happens.

## Even days {#even-days}

**Even days** spreads the week's load so that each day holds about the same, rather than full days and empty ones. It is meant for an illness that limits energy, such as ME/CFS or long COVID. It is set with the plan, in the Tasks ⚙, under [What a day holds](tasks.md#what-a-day-holds), and is off unless you turn it on.

What a day holds is learned from the days you said were too much, about right or too empty: it rises slowly, only after a stable week, and falls at once when a day that was too much follows a full one. **Lighter** or **Much lighter**, in the same place, start below your usual hours. With even days on, Free time stops offering movement and exercise unless you ask for them.

## Where it is kept {#where-it-is-kept}

On this device, in files of Sioul's own folders that only you can read: what you enter, the days that differ, the doses marked, each dose that fell due with the answers your devices gave, what each device did to remind you of it, what each medicine says besides its times, and your medicines' boxes. They go nowhere, unless you share between your devices: then they travel sealed, through your own synced folder ([Sharing](sharing.md)). The errands are the exception: they are tasks, and go to your task list.

## Going further {#going-further}

### The wake-up alarm {#the-wake-up-alarm}

On a phone with Sioul for Android: under the night in [Settings ▸ Hours](settings.md#hours), tick the mornings it rings on. It rings when the night ends, as each night is on the page: a night changed that day rings at its own waking, a night removed that day does not ring, and the night's menu and card have a switch, **Alarm for this night**, to turn it off for that morning only, or on for a morning you did not tick, even after midnight. **Wake up at…**, behind ⇕ beside **I'm sleeping** in the card **Now**, sets one waking alone, and names its morning: tonight's, or the next night's once you are up or this night is more than half over. The night ends then and its alarm rings then, ticked morning or not; the night after is as usual. A nap can ring at its end too, before its minutes to come back: every day it is kept, with **Alarm at its end** in its settings, or that day alone with the switch **Alarm at the end of this nap** in its menu and card. An older Sioul on a phone rings only the mornings ticked (the page says so on a computer, beside such an alarm), and forgets an alarm turned on for one night or one nap when it changes a day, and a nap's usual alarm whenever it writes anything of Health: update all your devices. It rings with the phone's alarm sound, very low at first and rising over half a minute, over the lock screen, until **I'm getting up** or **10 min later**, and ten minutes at most: then it stops by itself. **I'm getting up** stops the sound at once, then says your waking at that minute, as the card **Now** does; **10 min later** says nothing, and neither does the card swiped away. Pressed before the phone was first unlocked after a restart, the waking is said once it is unlocked, at the minute you pressed. It vibrates only when **Vibrate as it rings** is ticked, under the mornings (off at first). Tapping the next alarm in Android's notification shade opens your clock app's alarms, where Sioul's is among the others. Android's do-not-disturb lets alarms through. Android must let Sioul set exact alarms (Alarms & reminders): the setting says when it does not, with a button to allow it. Set on any of your devices, it rings on the phone only. On the phone, **Try the alarm** rings it ten seconds later, as a waking would, without changing anything: your night and your next alarm stay as they are; when Android refuses what it needs, it says why instead. Not yet tried on a phone.

**On several phones or tablets**, one rings and the others show the waking without a sound ("Your alarm at 07:00 rings on …"). It rings on the one you use most (Sioul opened there on the most days of the last two weeks), leaving out any device where Settings ▸ Devices says nothing comes while you sleep: to keep a tablet quiet at night, set its sleep cell to Nothing. Until the chosen device says it rings that alarm, both ring; and if the chosen device has not been heard from for two hours (its battery died in the night, it is switched off or lost), the others ring too. A device with an older Sioul rings every waking, as before.

**Your clock app's own alarms are yours.** Sioul never sets, moves or removes them, its do-not-disturb modes always let alarms through, and it never holds nor silences your clock app's notifications.

### What an AI agent sees {#what-an-ai-agent-sees}

An AI agent you connect ([Using an AI agent](ai-agent.md)) reads this page only while **Your own health** is open in Settings ▸ AI agents; until you set it, it follows **What you have not set yet**. Open, its `health` tool reads your prescriptions, medicines, meals, naps and nights, the pharmacy and renewal errands come as tasks under their projects, and the agenda gives a prescription's end. Closed, none of that reaches it: the errands, their steps and the time planned for them are left out of what it lists and counted, and it cannot change them. Whether a dose was taken is never given. Either way, one thing is told to it, so that it does not press you then: when now is a meal, a nap or sleep, and until when. It can start a meal now or end it ([I'm eating now](#im-eating-now)) only when you tell it so, and names the meal by its usual name alone. Open, it also reads [your sleep noted](#sleep-noted), and adds, corrects or deletes a line only when you ask.

While **Your own health** is open, an agent also reads, for each medicine, the meal a take follows, how often its reminder is said again, whether it needs a prescription, the days to keep ahead and what is left of its boxes; and, for each dose of today, when it falls due and when it was first reminded. When you ask it to, it changes those four settings of a medicine, and no other: its name, its dose and its times stay yours to change. It reads and changes a medicine's boxes as it does your other supplies ([Supplies](supplies.md#a-medicines-boxes)). Each change is said in the window, with **Undo**. An agent never reads whether a dose was taken, and never marks one.

## Why it works this way {#why-it-works-this-way}

Health follows trauma-informed computing (Chen et al. 2022), which asks software for safety, trust and the person's own choice. In practice: a first reminder, then one that says it is a repeat, only until you answer, never during sleep, and yours to turn off; nothing that says "missed"; everything set by you, and changed for one day in a tap; and when Sioul cannot know, it says why ("the phone was in use and last shared at 07:45").

Until December 2026 Sioul gave one reminder per dose and never a second. A single reminder that comes at the wrong moment is lost, and a dose can matter more than a notification: so the reminder is said again, plainly as a repeat, it stops by itself, and **Never** is one of its settings. A take with a meal offers three words and a number of minutes because leaflets and prescriptions say it that way; which one applies is never Sioul's to say.

The meals are designed with eating disorders in mind, from the research on them and on meal reminders. Eating at planned times, rather than waiting for hunger, is a shared first step of tested treatments for several eating disorders (CBT-E; NICE NG69), and hunger is an unreliable cue in several conditions, ADHD and depression among them. But in the studies of people who used meal reminders, the same reminder helped some and got in the way of others, and food numbers, logs, streaks, colours and "missed" messages are linked to harm in people at risk. So the meals keep time and nothing else: times you set, two notices at most, in words about the work rather than the food, names you choose, silence when a meal passes, and no calories, portions, weights, counts, streaks or colours. Nothing records whether a meal was eaten. The night and naps follow what you say rather than the clock: with a late bedtime, the clock's waking would bring notifications back in the middle of the sleep, and a press forgotten must never keep a whole day silent, so a night said ends at its expected waking. The sleep noted keeps hours in bed as you said them and nothing that grades them: chasing a better sleep score can itself keep people awake (Baron et al. 2017), and a diary a doctor reads asks only for the times. Of the spacing between meals, the research gives a ceiling, rarely more than four hours (Murphy et al. 2010), not a floor: three hours between meals is a guess, which is why a meal taken out for it comes back in one press, and the last meal of the day is never taken out by Sioul.

For an illness that limits energy, NICE's guidance (NG206) is to find a level of activity you can keep up, and not to raise it by fixed steps. Even days and what a day holds are built on that guidance.

What the research can and cannot say: the strong evidence supports regular eating and regular sleep themselves; how reminders should be designed rests mostly on small qualitative studies, of 11 to 41 people each; the evidence for pacing is thin, and most of the thresholds are informed guesses. Sioul has not yet been tested with the people it is made for: the research supports its design, not yet its outcome. People differ more than any default, which is why every part can be changed or turned off. The details, with the strength of each finding: [meals, naps and sleep](../dev/research/meal-prompts.md), [what a day holds](../dev/capacity.md), [the research on it](../dev/research/capacity-budget.md).

## Compared with other apps {#compared-with-other-apps}

As of October 2026, from each app's own documentation. This compares what each app does, not how well it helps anyone.

✓ documented; **partly**, with a note; ✗ not found in the app's own documentation (for Sioul: not built); ? not confirmed; — not applicable. Sioul's column was checked against its code.

**For everyone**

| | Sioul | Medisafe | MyTherapy | Apple Health | Visible | Bearable |
|---|---|---|---|---|---|---|
| Reminds each dose | ✓¹ | ✓ | ✓ | ✓ | ✗ | ✓ |
| Reminds again until the dose is logged | ✓² | ✗ | partly³ | ✓⁴ | — | ✗ |
| A dose marked on one device is known on your others | ✓⁵ | ✓⁶ | ✗ | ✓ | — | partly⁷ |
| Someone who helps you is told about your doses | ✗⁸ | ✓⁹ | ✗ | partly¹⁰ | — | ✗ |
| A history of doses, and a report for your doctor | partly¹¹ | ✓ | ✓ | ✓ | — | partly¹² |
| Refills and prescription renewals | ✓¹³ | ✓ | ✓ | ✗ | — | ✗ |
| Warns of drug interactions | ✗ | ✓ | ✗ | ✓¹⁴ | — | ✗ |
| Meals, naps and the night kept free in your day's plan | ✓ | ✗ | ✗ | partly¹⁵ | ✗ | ✗ |
| Shows no calories, portions or weight | ✓ | ✗¹⁶ | ✗¹⁶ | ✗¹⁷ | — | partly¹⁸ |
| A pause to move after sitting | ✓¹⁹ | ✗ | ✗ | ✓²⁰ | ✗²¹ | ✗ |
| Plans for an illness that limits energy | ✓²² | ✗ | ✗ | ✗ | ✓²³ | partly²⁴ |
| Shows a score, a ring or a streak | ✗²⁵ | partly²⁶ | ✗ | ✓ | ✓ | partly²⁷ |
| Reads a watch | partly²⁸ | ✗ | ✗ | ✓ | ✓²⁹ | ✓³⁰ |

1. A first reminder, quietly, on the device you are using; on a phone through Android's alarm clock, even when Sioul was stopped.
2. Every 15 or 30 minutes, on the computer you are using and on your phone, until you answer, the medicine's next dose falls due or twelve hours pass; never while you sleep; it can be turned off.
3. Several snooze options.
4. A follow-up 30 minutes later when a dose is not logged; Critical Alerts sound even when the phone is muted.
5. Sealed, through your own synced folder; only the device you are using reminds.
6. Through its account: "Synchronizes the family's medicine pillboxes to one place, in real time."
7. "Restore across devices", in its own App Store description.
8. By choice: nothing about your doses goes to anyone.
9. Medfriend, "a family member or loved one who gets notified if you miss a dose".
10. Your list of medications can be shared with a loved one.
11. No history, by choice: the page keeps no record of past doses. **Show to a doctor or pharmacist** fills the screen with the medicines you take now, each with its takes, how long you have taken it and who prescribed it.
12. What you entered can be exported.
13. As tasks: the pharmacy a week before a counted stock ends, or two days before the medicines run out by the prescription's rhythm; the doctor two weeks before the prescription ends.
14. In the U.S. only, including factors such as alcohol.
15. A sleep schedule with Wind Down reminders and a wake-up alarm; no plan for the rest of the day.
16. Weight is among the measurements it records.
17. The Move ring counts active calories.
18. It records them, and lets you hide calorie counts and weight: "a deliberate choice made to protect our community".
19. Every 45 minutes unless you change it, offered, never imposed; it can be turned off.
20. The Stand ring: standing and moving at least one minute in each hour, with reminders.
21. It tells you when you are over-exerting.
22. Even days, and what a day holds learned from the days you describe.
23. A daily PacePoints budget from heart rate, which its support team can adjust after your first four days, and a morning score out of 5.
24. Energy is recorded through the day, with correlations.
25. By choice: no goal, no score, no streak, nothing in red.
26. Daily, weekly and monthly progress.
27. An "energy score", the average of the energy levels you entered that day.
28. Sioul takes in a Garmin watch's body battery through Garmin's Personal API, by an extension, used only to lower a day, never to fill it. Sioul read a watch's files until 8 October 2026, when Garmin offered no official way in.
29. Its own band, made by Polar.
30. Through Apple Health, Google Fit or Fitbit.

**For technical readers**

| | Sioul | Medisafe | MyTherapy | Apple Health | Visible | Bearable |
|---|---|---|---|---|---|---|
| Says when it cannot know whether a dose was taken on another device | ✓ | ✗ | ✗ | ✗ | — | ✗ |
| Where your health data is kept | your devices, in files only you can read; the pharmacy and doctor errands, as tasks, where your task list is | Medisafe's servers, with an account | not stated | your devices; iCloud if you sync | Visible's servers, "an encrypted database" | Bearable's servers, encrypted before backup |
| Encrypted end to end between your devices | ✓¹ | ✗² | ✗ | ✓³ | ✗ | ✓⁴ |
| Free software | ✓ GPL-3.0+ | ✗ | ✗ | ✗ | ✗ | ✗ |

1. XChaCha20-Poly1305, with a key made from your passphrase by Argon2id; through a folder your own sync app carries.
2. It lists HIPAA, SOC 2 Type II, GDPR and ISO 27001; end-to-end encryption is not mentioned.
3. "If you have the default two-factor authentication enabled."
4. "Your data is encrypted and thus cannot be read by anyone but yourself."

Others do more in places: Apple's alerts for a dose sound even when the phone is muted; Medisafe's Medfriend tells someone who helps you about a missed dose; Medisafe, MyTherapy and Apple keep a history of doses and make a report for your doctor; Medisafe warns of drug interactions, and so does Apple in the U.S.; Visible gives a pacing budget from your heart rate, made for ME/CFS and long COVID; MyTherapy and Bearable record many more kinds of measurement and symptom.

??? info "Sources"
    All read on 8 October 2026.

    - **Medisafe**, its pages for patients and for downloading the app, and its own description in Apple's App Store (its help centre could not be read): <https://www.medisafe.com/solutions/for-patients>, <https://www.medisafe.com/download-the-app>, <https://apps.apple.com/us/app/medisafe-pill-med-reminder/id573916946>
    - **MyTherapy**, its home page and its own description in Apple's App Store: <https://www.mytherapyapp.com/>, <https://apps.apple.com/us/app/mytherapy-pill-reminder/id662170995>
    - **Apple Health**, Apple's iPhone and Apple Watch user guides on medications, sleep schedules, sleep and daily activity, and its Health page: <https://support.apple.com/guide/iphone/track-your-medications-iph811670c81/ios>, <https://support.apple.com/guide/iphone/learn-more-about-your-medications-iph2fcefa8d6/ios>, <https://support.apple.com/guide/watch/medications-apd3dd24d78b/watchos>, <https://support.apple.com/guide/watch/set-up-sleep-schedules-apd830528336/watchos>, <https://support.apple.com/guide/watch/track-your-sleep-crpxel1lvun9/watchos>, <https://support.apple.com/guide/watch/track-daily-activity-apd3bf6d85a6/watchos>, <https://www.apple.com/ios/health/>
    - **Visible**, its home page, its FAQ, its article on the Morning Stability Score and its help on POTS: <https://www.makevisible.com/>, <https://www.makevisible.com/faqs>, <https://www.makevisible.com/blog/introducing-the-morning-stability-score>, <https://help.makevisible.com/en/articles/10632758-can-i-use-visible-if-i-have-pots>
    - **Bearable**, its home page, its help on entering data, and its own description in Apple's App Store: <https://bearable.app/>, <https://bearable.app/support/howto/configure-and-enter-data-into-bearable/>, <https://apps.apple.com/us/app/bearable-symptom-tracker/id1482581097>

## For technical readers {#for-technical-readers}

**Files.** `health.toml` (what you enter), `health-days.toml` (the days that differ), `health-gestures.toml` (the gestures of the day), `health-medicines.toml` (what each medicine says besides its times: a take's meal, its reminders said again, how it is bought), `health-supplies/` (your medicines' boxes, as a list of supplies), `sleep/<year>.toml` (your sleep noted) and `readings/<year>.toml` (your watch's readings) in Sioul's data folder (`~/.local/share/sioul/` on Linux); `health-state.toml` (doses marked, reminders given, errands made, chat minutes), `health-doses.toml` (each dose that fell due, and each device's answer), `health-reminders.toml` (what each device did to remind each dose, kept two days) and `health-back.toml` (for a medicine taken every few hours, the next doses to put back when a mark is taken back or its time corrected, kept a week) in its state folder (`~/.local/state/sioul/`). There too, `needs-today.toml` notes which of the day's meal, nap and night notices this device gave, and `dose-repeats.toml` when this device last reminded a dose again; neither is shared. On Linux and macOS, each is written whole beside its place, then moved into it, readable by you only (mode 0600), in folders only you can open (0700), whatever the system's default; on Windows, in your profile's own folders.

**Doses as records.** Each dose that falls due is a record your devices share. The device that sees it fall due opens it; the first to capture your answer writes it, with when you took it. Each device writes only its own entries, so the sharing never has two devices overwriting one another; answers are merged when read, the earliest first, and answers that differ are all kept. Records are kept nine days.

**How Sioul knows.** Each device says of itself, in the sharing folder, when it started, whether it closed cleanly, whether it is in use, and when it last shared. A dose due at a time T is known not taken only when every other device that counts either closed cleanly (everything it wrote has been read here; closed before T, once the news of its openings, as measured lately while this device's own news came in time, and two minutes for clocks, had the time to come) or is in use and has shared since T and within the last five minutes, allowing two minutes for clocks. A device in use and silent for an hour may have stopped without closing: Sioul doubts. One silent for seven days stops counting. A device is declared off by you, never by a guess. A reminder in doubt waits up to ten minutes for news, then comes titled **Check first**.

**The medicines' presets.** Their numbers are in `config.toml`, under `[presets.<name>.params]`: `days = 14` for `prescription-renewal`, `days = 2` for `pharmacy-by-rhythm`, `days = 7` for `pharmacy-by-stock`, `prescription-renewal-by-stock` and `pharmacy-without-prescription`, and `counts = "due"` or `"taken"` for `medicine-stock-follows-doses`. The Rules page has each one's switch; these numbers have no setting in the window yet.

**Reminded again, and with a meal.** A repeat is counted from the dose's first reminder known shown on any device, so every device uses the same clock; it writes nothing in the files your devices share, only when this device last repeated. A take with a meal keeps its clock time as the dose's name: two devices that see the meal at different times still hold one dose and one answer. The dose files themselves did not change: an older Sioul reads them as before, reminds each dose once, at its clock time, and the new settings travel only once every device reads them.

**One device reminds.** The device you used most recently keeps the medicines' reminders, through a lease in the sharing folder that follows you, and acts once it has kept them a minute and a half, time for the others to know ([Sharing](sharing.md#some-things-one-device-at-a-time)).

**A record that never reads as empty.** The record of doses is changed under a lock shared with the sharing. If it cannot be read, is empty though it was written, or vanished though a witness file says it existed (one beside it, one with your medicines), it is rebuilt from every device's records, the broken one is kept aside, and the doses of the day before and of the rest of that day stay "not known": a dose can be marked ahead of its time, so its mark may have been in what was lost.

**On an Android phone.** The next two days of doses (48 hours) are given to Android's alarm clock as exact alarms, which wake Sioul at each one, even when it was stopped; Sioul reads your other devices' news on your Nextcloud first, where the sharing folder is found there, else asks your sync app to look first, when the app offers a way. When neither brings anything at the dose's time (the phone offline), a device last known closed is no longer taken as closed: the reminder says to check first, with when that device closed. Without permission for exact alarms, a reminder can come up to an hour late, and the page says so. The "Doses" channel has Android's default importance.

**Sealed between devices.** The **Health** part of Sioul's sharing carries the `health` files named above (all but the two said not shared), your medicines' boxes, your sleep noted and your watch's readings, merged entry by entry, sealed as every part is: XChaCha20-Poly1305 (a random 192-bit nonce each), each record bound to the device that wrote it, its place and its time, under a key made from your passphrase (12 characters at least) by Argon2id (64 MiB, three passes), and kept as the derived key in each device's keyring ([Sharing](sharing.md#what-it-protects-and-what-it-cannot-hide)).

**Even days.** The plan is made once to see the week's load, events included, then again with each day held to the week's mean on each cost, never above 85 % of its budget ([What a day holds](../dev/capacity.md)).

**What leaves the device.** Health itself makes no network request. What leaves the device is the sharing folder, carried by your own sync app, and the errands, which are tasks and go wherever your task list is kept. An AI agent's tools (`sioul mcp`) read Health and the errands only while **Your own health** is open, and never whether a dose was taken; `now` says that now is a meal, a nap or sleep, and until when.
