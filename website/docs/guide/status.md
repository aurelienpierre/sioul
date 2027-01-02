---
description: What is built in Sioul and how far each part was tried - feature by feature, whether it is in the code being developed (main), in the published version it was checked against (0.7.1, 30 December 2026), tried with a real service, device or AI client, or only against stand-ins, and what is not built.
---

# What is built, and how far it was tried {#status}

This guide describes Sioul as it is being developed (the code on `main`). The version you can download is the latest one on [the releases page](https://github.com/aurelienpierre/sioul/releases/latest). This page was checked against **0.7.1, published on 30 December 2026**: what `main` holds since is listed under [Since 0.7.1](#since-the-release); later versions hold it. This page says, for each significant part of Sioul, where it stands:

- **In main**: in the code being developed, which this guide describes.
- **In 0.7.1**: in the version published on 30 December 2026, the one this page was checked against. Where 0.7.1 has a part without something this guide describes, the column says what it lacks.
- **Tried for real**: run with a real service, a real account, a real device or a real AI client, and with which.
- **Stand-ins only**: tried only against programs that imitate the service, in Sioul's tests.
- **Unknown**: no trial is on record, either way.

For an AI agent, **connection tested** means that the client started `sioul mcp`, listed its tools and got an answer from one; **whole workflow tested** means that someone used it to read and prepare real work, through to the result in Sioul's window.

What each part needs from a server or another program, feature by feature: [Works with](compatibility.md). What is planned, and in what order: [the roadmap](../dev/roadmap.md). Checked against the code on 28 December 2026, then against what 0.7.0 and 0.7.1 changed on 30 December 2026, at 0.7.1's commit ([`4093828b`](https://github.com/aurelienpierre/sioul/commit/4093828b7)): what changed after it may not be here yet. A trial not written here is not on record. How the code is tested: [How Sioul is tested](testing.md).

## Since 0.7.1, on main only {#since-the-release}

These changes are on `main` and come with the next version; whether each was tried for real is not on record.

- **A list on the phone's home screen**: the card "Sioul — List" shows a note or a task's checklist, its boxes ticked from the home screen ([Notes](notes.md#reading-and-writing)). Not tried on a phone yet.
- **The sender's contact card, one press away**: **Contact card** on a text, an e-mail, a phone's message and a received paper letter opens the sender's card, or fills a new one, or adds the number or the address to a card you have ([From a message to a contact card](contacts.md#from-a-message)). A contact added from a text now has its number. Tried with stand-ins only.
- **What a paper letter says, put right**: **Correct…** on a scanned letter shows its sender, their address, its subject, its dates and its amount; what you confirm is never changed by a new reading nor by an AI agent. The subject shows under the sender, and **Into the agenda** no longer makes a second event for one letter ([Papers and letters](papers.md#correct)). Tried with stand-ins only.
- **Every link opens its thing**: a text, a website without `https://`, a bookmark's file, a record or a note of a client's file, from a note, a card or a list, opens where it lives in Sioul, on that very thing; what is gone is said. Tried with stand-ins only.
- **Back after links**: **Back to: …** above the page on a computer, the arrow and Android's Back on a phone, return to where you were, one link at a time. Tried with stand-ins only.
- **Texts and contacts tied by themselves**: a contact's card lists its conversations by text, and a conversation opens its contact's card, by the phone number. Tried with stand-ins only.
- **A page for your clients**: today's and tomorrow's, every client, one search, and a file for each with its sessions, notes and attachments ([Your clients' files](client-files.md)).
- **Your signature** can hold a photo, a logo and links ([Your accounts](accounts.md#your-signature)).
- **Your signature's picture on a letter**: drawn above your name when you ask for it, letter by letter; **Write a letter** beside a contact's postal address opens one addressed to them; a letter you answered by letter says so; **A letter to the sender** in an e-mail's **Add ▾** ([Papers and letters](papers.md#writing-a-letter)). Tried with stand-ins only.
- **Medicines and doses, made again**: a take can follow a meal, a dose you have not answered is reminded again, and a medicine's boxes can be counted, read from their code, to say how many doses are left and when to go to the pharmacy, with or without a prescription ([Health](health.md#its-boxes)). Tried with stand-ins only, on no device yet.
- **Your own envelopes** for written letters, measured once with a printed test sheet, and **one letter for several recipients**, a copy each in the same PDF, and the United States' other arrangement, the date and the closing from the centre ([Papers and letters](papers.md#your-own-envelopes)). Tried with stand-ins only, not yet on paper.
- **A call from an office that is closed now** says when it opens, on the Porch, and **Call back when it is open** makes the call wait for its hours ([Calls](calls.md#calls-missed)).
- **A signature taken from a phone's photo** stands upright, however the phone was held.
- **Your bookmarks on your other computers**, their folders, files and captures with them, sealed on the way: a part of its own in **Settings ▸ Sharing** ([Sharing](sharing.md#what-travels-from-this-device)). Tried between stand-in devices only.
- **A bookmark changed on two devices at once** holds both changes; when both changed the same field, the later change stands, and the other is among the earlier versions. A bookmark taken out on one device and changed on another keeps its file and its captures. Tried with stand-ins only.
- **Your bookmarks on the phone**, once its files are sealed: your folders, your list, what your computers captured, and a new web address kept ([Bookmarks](bookmarks.md#on-a-phone)). Tried with stand-ins only.
- **Bookmarks from your browser**: bring in the file Firefox, Chrome or Safari exports, folders kept, and write yours out to a file any browser imports ([Bookmarks](bookmarks.md)). Tried on sample files only.
- **A capture stopped goes on later**: a list or a website stopped before its end is taken up from its next page, in the same capture ([Bookmarks](bookmarks.md)); while a page another of your devices captured is still on its way, it waits; if the rest has not come in a day, it takes the page again. Nothing is taken away meanwhile. Tried with stand-ins only.
- **Your own S/MIME certificate**, from a `.p12` file, signs and encrypts your mail and opens what is encrypted for you: **Import a certificate…** in Accounts, then the same **Sign** and **Encrypt** boxes ([Mail](mail.md#s-mime)). Tried with OpenSSL only, not yet with Outlook nor Apple Mail.
- **Mail signed with a certificate** (S/MIME) is checked when you open it: the shield says **Author confirmed** when the certificate is the sender's, and the full head shows the certificate. A signed message whose text was inside its signature now shows its text ([Mail](mail.md#s-mime)). Tried on messages signed by OpenSSL only, not yet on real ones.
- **Each check of a sender** has its line under **Why it is here**, in the open message's full head ([Mail](mail.md#how-a-sender-is-checked)).
- **Author confirmed** on a signed message now asks for a key known before it: the first message that brings its own key no longer confirms itself ([Mail](mail.md)). Tried with stand-ins only.
- **What there is to pay** for a task or an event, a bus fare or the laundromat, typed in one go; the money to have on you is said the evening before, on the day itself and in the event's reminder; it is planned in the project's budget, and the line follows the task ([Tasks](tasks.md#what-there-is-to-pay)).
- **In writing**: a sheet that says how to communicate with you, joined to a message or a letter as a page, and your ready sentences, put in with one press; an AI agent can use both in what it drafts ([Contacts](contacts.md#in-writing)). Tried with stand-ins only.
- **A call to make**: its task holds what to say first and your references, then opens a message that confirms what was said ([Tasks](tasks.md#a-call-to-make)). Tried with stand-ins only.
- **A project handed over**: one page for someone who helps you, made from what the project holds, by mail or as a PDF, with the steps you hand over ([Projects](projects.md#handing-a-project-over)). Tried with stand-ins only.
- **Earlier versions of what is sealed**: listed in the window, read, and put back with one press ([Settings](settings.md#sealing)). Tried with stand-ins only.
- **A payment in another currency**: what it came to in your books' currency is said in the window ([Time and invoices](time.md#paid-and-credit-notes)).
- **A project's own models of task** changed where a rule names one, under **This model of task** ([Projects](projects.md)).
- **An agenda left out of What comes**, by a switch in its card; the bins' collections start so ([Agenda](agenda.md)). Tried with stand-ins only.
- **An account's servers corrected** in place, without removing the account ([First steps](first-steps.md#correct-servers)). Tried with stand-ins only.
- **What still waits from your other devices**, in Settings ▸ Sharing: how many files, their size, since when ([Several devices](sharing.md)). Tried with stand-ins only.
- **The overview of Budgets scrolls again**: in 0.7.0 and 0.7.1, what is under the first screen can't be reached. The lists of Budgets and the Porch's calls and texts also stay where you were when a line changes. Tried with stand-ins only.
- **The space your sharing folder takes**, by kind, with the room left on its server when the server says so ([Several devices](sharing.md)). Tried with stand-ins only.
- **Alarms set by another program** show in grey beside your reminders, on an event and on a task, and × takes one off; a small bell on the date says there is more than the usual reminder ([Agenda](agenda.md)). Tried with stand-ins only.
- **What Sioul adds to an event or a task** (its ties, the time kept around it) comes back when Thunderbird, KOrganizer or Outlook's add-in saves it without them ([Good to know](every-app.md#good-to-know)). Tried with stand-ins only.
- **A copy of what Sioul seals** (a backup, a broken computer's disk) opens on another computer with a way back you kept: `sioul store export --from`, or, without Sioul, a small program whose format is written down ([Without Sioul](without-sioul.md#what-is-sioul-s-own)). Tried on made-up data only.
- **A mail server that refuses for a moment**, or restarts in the middle, no longer makes mail disappear from Sioul, nor leaves some of it unfetched; each folder is checked once more after the update. Tried with stand-ins only.
- **What you are writing stays**: a letter that can't be saved keeps its window open with the reason, and is saved every half minute; the files of a text that did not go stay with it; a text typed in one conversation is there when you come back to it; Ctrl+Enter saves the value you just typed. Tried with stand-ins only.
- **A mail whose server never says whether it took it** is not sent again by itself: Sioul says that it may have left, and keeps the draft; an invitation waits for your word on the event's card. Tried with stand-ins only.
- **A cancelled meeting whose server never says whether it took the message**, or whose message was cut because Sioul stopped, leaves that message in Drafts, and Sioul says so. When a hidden copy (Bcc) has no answer, Sioul names whom it was for. Tried with stand-ins only.
- **Several messages put in the trash** leave alone those that are there already, and in an open message the Delete key deletes nothing for good: its button alone does. Tried with stand-ins only.
- **The keyboard stays where you type**: in a reply on the Porch as its messages change, in Mail's search as its list changes; two quick moves in the agenda are both kept, and a key given to one command leaves the other. Tried with stand-ins only.
- **What an AI agent wrote** is undone whole or not at all, a page for someone with its PDF and its draft message included. Tried with stand-ins only.
- **What you undo** is undone in the project's budget too: a payment taken back takes its planned line away. Tried with stand-ins only.
- **A task's time in another agenda** no longer names the people you care for when the task's own list is marked so. Tried with stand-ins only.
- **A settings file that can't be read for a moment** no longer makes your agendas forget whose they are. Tried with stand-ins only.
- **Refresh** leaves alone a subscribed calendar whose server asked to come back later. Tried with stand-ins only.
- **A certificate file that holds an authority alone** says so, and the authority is recognised only if you press the button; one that comes with someone's certificate is never recognised. A certificate someone made for themselves can be kept for their address alone; recognised as an authority, it confirms their own mail too. Tried with made-up certificates only.
- **A signature made for another day** than its message's no longer confirms its author: an old signed message sent again under another subject says so. A certificate you stopped keeping is not kept again by itself, and confirms nobody, even when its authority is recognised. Tried on messages signed by OpenSSL only.
- **A client seen through a repeating appointment** has a record for each time: the second week no longer opens the first week's. Tried with stand-ins only.
- **A client's record** keeps its own day when another one's was changed before, and a note opened from the search keeps its folder. Tried with stand-ins only.
- **A client changed on two devices at once** holds both changes; where both changed the same thing, the page shows the other version ([Your clients' files](client-files.md)). Tried with stand-ins only.
- **A client whose record can't be opened** is said on the page, never left out in silence; on a phone, what Sioul refuses on a client's page is said there. Tried with stand-ins only.
- **Two records joined for one client**: what each said stays, and nothing typed is removed. Tried with stand-ins only.
- **The last day a client came** is kept once their appointments are deleted or their series ended: the time you keep a file counts from it ([Your clients' files](client-files.md)). Tried with stand-ins only.
- **New ▸ A client**, from any page: a name is enough, with or without an address book. A client made by an invoice opens at once. Tried with stand-ins only.
- **An appointment moved to another day** keeps the record already begun for it. Tried with stand-ins only.
- **A client joined twice, then set apart again** has its description and its ties back, and stays kept from your AI agents if either was. Tried with stand-ins only.
- **Hand over…**: when the message can't be made, the steps you ticked are handed over all the same. Tried with stand-ins only.
- **An accented letter** in a contact's name, a client's contact or a delivery report no longer stops Sioul, as it could when it stood at one precise place of the text.
- **10 more minutes** on the phone's notification of a task in the background, beside **Go back to it**; the task's card says until when it waits ([Tasks](tasks.md#in-the-background)).
- **A gesture of the day**, such as brushing your teeth: one quiet notice after a meal, at waking or in the evening, and nothing kept of it ([Health](health.md#a-gesture-of-the-day)).
- **A note, a task's notes, an event's notes or a mail being written** keep every no-break space they held. Opening and leaving such a note rewrote them as plain spaces.
- **A signed S/MIME message** no longer lists its signature as an attachment.
- **The night your watch measured** is used for a night you said nothing of ([Health](health.md#your-watch)).
- **Agendas** say whose each is, who sees it and what its server lets you do, on one row each ([Agenda](agenda.md#several-agendas)).
- **The day's tasks**: household chores are laid first in the hours set for them; a task that today gives no time says why; what was asked for an earlier day stays on today's page, with a filter to show it, hide it or see it alone ([Tasks](tasks.md#the-day)).
- **Errands go together by place**, with the time to get there and back around them ([Tasks](tasks.md#the-day)).
- **An office's exceptional closures** are kept on its card, and nothing is planned there on those days ([Contacts](contacts.md#opening-hours)).
- **The time to get to places**, worked out on your device once you say how you usually go, and errands put on the way of an appointment ([Tasks](tasks.md#the-day)).
- **What comes before an appointment** cannot wait, by itself; it is set aside when the appointment is cancelled or deleted, and comes back with it ([Tasks](tasks.md#a-task-before-an-event)).
- **Wake up at…** names the morning it is for, and said in the morning it is the next night's ([Health](health.md#the-wake-up-alarm)).
- **Refresh everything** asks every server, and tries again what one had refused ([Your accounts](accounts.md#refresh-everything)).
- **A text to send from a computer** reaches the phone even while a big change of your data is still on its way ([Several devices](sharing.md)).
- **Every card's details** are laid out alike: its type with its icon, one height for the fields.
- **AI agents on a profile from before 15 December 2026**: the Porch says once what they still reach, and opens their settings ([An AI agent](ai-agent.md)).
- **What AI agents read** weighs less: the essential of a task, an event or a paper first, and its other details by group, when the agent asks for them ([An AI agent](ai-agent.md)).
- **What AI agents reach** is wider: how a day went, in your words; what each device shares; a refresh; the rules that say in which budget a bank account's movements count; and what you open to them, which they can say by the name of its row ([An AI agent](ai-agent.md)).
- **From the terminal**, `sioul refresh` and `sioul extensions` ask Sioul's open window to refresh everything, or one extension.
- **Invoices for care** exempt from VAT, in France, say their own article ([Your country's rules](time.md#your-countrys-rules)).
- **The invoices of a long history**, brought by an extension, all get their PDF, and one changed at the service gets its new one. Tried with stand-ins only.
- **With a keyboard**, Alt+Left and Alt+Right move an event or a block of time by a day in the Agenda, and Ctrl+Up and Ctrl+Down go from conversation to conversation in Mail ([The keys](first-steps.md#keys)). Tried with stand-ins only.
- **A task spread over hours** (bread, laundry, a letter that waits for its answer) says under each step the wait it starts, until when at the latest the next one can be done, and both its lengths: "45 min of work over 26 h" ([Tasks](tasks.md)). When starting now would put a step during an appointment, a meal or the night, it says when to start instead. Tried with stand-ins only.
- **A short wait between two steps** (under three hours) puts the next step in the background by itself, with the minutes left on the timer ([Tasks](tasks.md#in-the-background)). Tried with stand-ins only.
- **The window no longer waits** while a text is sent, a conversation archived or deleted, a picture of a text opened, a scan linked, a printed invoice copied or "How was it?" written: each is made aside, and what you typed stays until it is done. Words of a text that could not be sent come back to its box. Tried with stand-ins only.
- **On a phone, a notification about a setting** (do not disturb, the people who reach you, address books, languages) opens that setting. Tried with stand-ins only.
- **What agents changed**: a dated list of the last 30 days in Settings ▸ AI agents, with Undo while it can be ([An AI agent](ai-agent.md)). Tried with stand-ins only.
- **Connecting an AI agent**: Settings ▸ AI agents gives the command this computer needs, with Copy, and the AppImage serves agents without being unpacked. The window says once when an agent was refused a project you keep ([An AI agent](ai-agent.md#connecting)). Tried with stand-ins only.
- **An extension can be tried whole** without an account at its service ([For developers](for-developers.md)).
- **The list of problems** ([Settings ▸ Problems](settings.md#problems)): built, tested with stand-ins only. Not tried yet on a real phone over USB.
- **The last connections** ([The connection log](privacy-security.md#the-connection-log)): built, tested with stand-ins only. Not tried yet with real servers nor on a phone.
- **At rest**, the window and the phone do less work: what is new from another device is read once.
- **The card Now** is one list of lines: one press says what you are doing or what may reach you, one word ends it, and F8 opens it ([Pauses](pauses.md#what-you-say-about-now)). **Reachable** is gone: **Let everything through** does it, and lets numbers nobody knows ring too ([What reaches you](notifications.md#let-everything-through)). **Fetch mail every minute** is in the menu of the places' refresh button, and only fetches.
- **The keyboard** goes further: Escape steps back from where you are, the Menu key opens a row's menu, Tab leaves every text, rows can be selected with Shift and the arrows, and Alt with an arrow moves a task, a step or a message; keys go to Settings, to the next place, tab or part of the window, and to the page's search ([First steps](first-steps.md)).
- **The palette** (Ctrl+K): one field that finds what can be done, the places, the settings by their names and your own things ([First steps](first-steps.md#the-palette)).
- **The keys can be changed**: [Settings ▸ Keys](settings.md#keys) gives the window's commands other keys, or none.
- **What each app of your phone sends your computers** can be set by an AI agent from a computer, and the phone can ask for your yes first ([Notifications](notifications.md#messages-on-your-computers)). Tested with stand-ins only.
- **Undo** after saving an event's form, after **Done, filed** and **Move…** on a letter ([Papers and letters](papers.md)). Tried with stand-ins only.
- **A rule you add** no longer makes the others miss a change that came at the same moment ([Rules](rules.md)). Tried with stand-ins only.
- **Receiving mail asks less of your server**: where it numbers its changes, a round asks only what changed, not every message's flags ([Works with](compatibility.md)). Tried with Dovecot, a test server.
- **A subscribed calendar** whose server asks for a wait is left alone until then. Tried with stand-ins only.
- **Two clients who are one person** joined, and an attachment moved to another folder of a client's file ([Your clients' files](client-files.md)); what another device wrote under the joined one meanwhile follows, and nothing either file says is dropped. Tried with stand-ins only.
- **A refused payment** makes one task per sender, however many notices come, and the message that says a payment of the same amount went through marks it done ([Rules](rules.md#presets)). Tried with stand-ins only.
- **A note changed on two devices**, boxes ticked on each for example, is put together in one note when the changes are in different places; the same line changed on both, or words written under a box that the other device removed, still keep both versions ([Sharing](sharing.md)). Tried between stand-in devices only.
- **A code by mail at night** makes a sound only when its sender is proven and you already deal with them; the others wait on the Porch ([The Porch](porch.md#codes-and-links-come-at-once)). Tried with stand-ins only.
- **An agenda, a task list or an address book on this device only**: chosen when it is made, it stays on that device, and the sharing never takes it to the others ([Agenda](agenda.md#agendas-on-their-servers)). Tried with stand-ins only.
- **It names the people I care for**, a switch on an agenda for a care practice's appointments: outside Sioul's window they are "An appointment" and its time, and neither AI agents nor rules read them ([Several agendas](agenda.md#several-agendas)). Tried with stand-ins only.
- **Count**, in Clients: figures over every client's records, by month, by client or by choice, kept by a name or written for a spreadsheet ([Count](client-files.md#count)). Tried with stand-ins only.
- **A client's file changed on two devices at once**: the client's page shows the other version, to use, keep beside or discard ([A client's page](client-files.md#a-clients-file)). Tried with stand-ins only.
- **How long you keep a client's file**, in Clients ▸ ⚙: said on the page once the time is over ([Clients and their files](client-files.md#the-page)). Tried with stand-ins only.
- **Archive a client by itself**, in Clients ▸ ⚙: the clients you have not seen for the years you choose leave the list, their files kept ([Clients and their files](client-files.md#the-page)). Tried with stand-ins only.
- **AI agents** can no longer change the folder where scans arrive, and read of a file attached to a letter its name, never where it is on the disk ([Using an AI agent](ai-agent.md)). Tried with stand-ins only.
- **Hardening** of what Sioul writes outside its own folders.
- **A medicine's form left open** no longer writes old times over what changed meanwhile on another device; a medicine every few hours keeps its rhythm when you save its form; a new medicine is never made twice ([Health](health.md)). Tried with stand-ins only.
- **A medicine every few hours whose interval you change** goes on from the last dose you took: the next one comes one new interval after it, or now when that is past, whichever of your devices marked it. An interval you put back gives back its next dose, and a dose you have not marked stays open ([Health](health.md)). Tried with stand-ins only.
- **A dose marked by mistake, or late**: for a medicine every few hours, a mark taken back after the next reminder never brings the dose after it too soon, and an older dose you mark late, or whose time you correct, never moves the next one you were reminded of: that one is reminded again once its hours have passed ([Health](health.md)). Tried with stand-ins only.
- **Two devices that could not exchange for hours**: for a medicine every few hours, once they have, the last dose either of them reminded you of stays open and the next one comes its whole interval after it; and on a phone, the notification of a dose you marked elsewhere goes, even more than a day after its time ([Health](health.md)). Tried with stand-ins only.
- **A dose's reminder says when its medicine was last marked taken** when that is close, for medicines at set times too ([Health](health.md)). Tried with stand-ins only.
- **A waking your watch measures too early** no longer moves breakfast and the medicines tied to it; a reading you correct always wins over the watch's ([Health](health.md#your-watch)). Tried with stand-ins only.
- **On the phone, an earlier dose's reminder goes** when the next dose of the same medicine is reminded, and a meal, a tie or a repeat changed on your computer reaches the phone's alarms at its next exchange ([Health](health.md)). Tried with stand-ins only.
- **When the record of what your rules did loses lines** (a damaged file), no rule acts until it is mended, so that none acts twice: the Rules page says so, and **Check and mend…** mends it, sealed or not, shared or not ([Rules](rules.md)). Tried with stand-ins only.
- **A dose's reminder on the phone stays** when you tap it, or tap several folded together: it goes once the dose is answered, or twelve hours after it shows, when your sleep held it too. **Taken at 08:03** makes no sound. A meal moved for a day moves the reminders of the doses that follow it at once ([Health](health.md)). Tried with stand-ins only.
- **A code, an account or a card number in an HTML e-mail** is hidden from your AI agents however the page cuts it: cell by cell, block by block, with wide or invisible blanks or hyphens between its pieces, or in an e-mail with no text version ([AI agents](ai-agent.md)). Tried with stand-ins only.
- **An amount typed in a client's file** that reads two ways, "1,500" in French or "0,125", is refused and says how to write it; it was kept a thousand times too large ([Your clients' files](client-files.md)). Tried with stand-ins only.
- **Check and mend…** mends every record your devices share, calls, texts and notices as well as your rules', on files that are not sealed too; its damaged copies now go after 30 days. A damaged record is no longer cut short by the daily clearing of old lines, and lost lines are looked for again while a file of the sharing folder is missing or does not read, for an hour of exchanges at most (longer on a phone that exchanges seldom) ([Settings](settings.md)). Tried with stand-ins only.
- **A folder of bookmarks deleted, then its parent renamed** or the same name made again within ten seconds: the deletion is finished first, so nothing comes back and the new folder stays. Tried with stand-ins only.
- **A new agenda, a subscription and a saved choice of agendas** can be for your household too ([Agenda](agenda.md)); **When it repeats**, chosen on a movement that does not repeat, is asked about instead of dropped ([Budgets](budgets.md)). Tried with stand-ins only.
- **The wind and the air in words**, in the status line, in the weather's pop-up and on the phone's card: the wind's speed and where it comes from, with an arrow, hour by hour; "Air: good" to "Air: extremely poor" instead of an icon ([The weather and the air](weather.md#the-wind)). Tried with stand-ins only.
- **The recovery code is read whole on a phone**: 0.7.1 cut its end there, so a code copied by hand from a phone may be incomplete: make a new one. **Save as file…** and **Print…** say done only once the file is written and read back; Sioul asks two of its groups back before it counts on a code; and a phone that lost its key takes the code in Settings ▸ Sealing ([Privacy and security](privacy-security.md#on-a-phone)). Tried with stand-ins only.
- **A recovery code that may lack its end** is said on the phone, in Settings ▸ Sealing, until you make a new one. A code copied there is marked as sensitive, and the screen can't be captured while it shows. Tried with stand-ins only.
- **A file you replace on a phone** is no longer deleted when Sioul can't write over it. Tried with stand-ins only.
- **A shared file whose last copy is damaged** no longer loses its last changes on your other devices. Sioul shows its earlier version, says so among its problems and in Settings ▸ Sealing, and sends nothing of it as taken out; once **Check and mend…** has mended it, your other devices give those changes back, and what they changed meanwhile wins. What you change or take out here while it waits goes to your other devices as usual; where Sioul cannot know which is later, it takes nothing out. Putting everything back in clear waits for that ([Settings](settings.md#sealing)). Tried with stand-ins only.
- **What you change while your devices exchange** is never written over by an older change from another device: yours stays and goes to all of them. The last client, project, budget or supply you take out of a list no longer comes back a minute later, and a list file left blank by accident takes nothing out of your other devices. A line under "Where you stopped" marked done goes from them too. Tried with stand-ins only.
- **On a phone, the keyboard no longer hides what you type in**: choosing the weather's place, and giving back two groups of a new recovery code, stay above it, and in a long text so does the line being typed. Putting the keyboard away leaves the page where you scrolled it, and a pop-up or a form opened again brings no keyboard up by itself. Android's Back closes the forecast first. Tried with stand-ins only.
- **The phone's card in a large text**: the wind takes two lines, the hours beside the weather show whole, fewer of them, and on a low card the forecast's credit is no longer cut off ([The weather and the air](weather.md#the-wind)). Tried with stand-ins only.
- **A recovery code printed** has its title and its sentence large enough to read, and the long buttons of Settings ▸ Sealing take a second line instead of being cut short. Tried with stand-ins only.
- **Bookmarks imported into a folder you have just deleted** are kept: the deletion is finished first. Tried with stand-ins only.
- **The air in the status line is the air now**, or the worse air to come with its hour: "Air: moderate from 12:00". The line for effort says worse air later too; a wind that turns slowly over a part of a day says "changing direction"; an old forecast says when it was fetched. On a phone's narrow line, bad air now shows even when the worse air to come does not fit ([The weather and the air](weather.md)). Tried with stand-ins only.
- **A medicine you just added** asks nothing of the doses due before you added it, nor one started again of those of its pause ([Health](health.md)). Tried with stand-ins only.
- **On a narrow phone**, the long boxes, choices and buttons of Health stay whole, in large or wide letters too. Tried with stand-ins only.
- **When your phone changes time zone**, a dose that comes again at the same hour there is reminded once, with no second notice to check in Sioul ([Health](health.md)). Tried with stand-ins only.
- **A link that resets a password or signs you in** is hidden from your AI agents however the page writes it ([AI agents](ai-agent.md)). Tried with stand-ins only.
- **When what is sealed can't be opened**, Sioul says why: a file in use, a full disk, a damaged file, or a newer Sioul. Tried with stand-ins only.
- **Typing in a form on a phone** no longer closes the keyboard at each letter (the collections of bins, mail filters, rules, needs, supplies and others), words being typed stay when the form is read again, and every field and button of a card's row has the same height at every text size. Tried with stand-ins only.
- **The supplies' inventory** is as wide as the window, each column straight under its name, with the lot number, the expiry and the area; Supplies filters by area on its three tabs ([Supplies](supplies.md#the-page)). Tried with stand-ins only.
- **Lots keep their counts**: an expiry or a lot number typed on a lot no longer changes how many any lot holds, and a count typed on one lot changes that lot alone. Tried with stand-ins only.
- **The columns you choose in the inventory** stay chosen: 0.7.1 showed its own again at once. Tried with stand-ins only.
- **Supplies in lots**: several boxes read at once from a photo, or one after another, wait as rows to fill in; a lot keeps the day it was opened and how long it keeps then. Tried with stand-ins only.
- **Words typed stay with what they were typed for**: in 0.7.1, words typed in what an event needs, or a place left open, could be saved into the next event opened. Tried with stand-ins only.
- **What an AI agent may stop sharing** follows what you opened to it: a part of the sharing, your health or your calls for one, is switched by an agent only when it may change what that part carries ([AI agents](ai-agent.md)). Tried with stand-ins only.
- **A signed message sent again by someone else** is no longer given to an AI agent as confirmed: when the check of its sender fails, the agent reads « Not confirmed », as you do ([AI agents](ai-agent.md)). Tried with stand-ins only.
- **Undo of an agent's change to a draft letter** gives its PDF back too: it kept the agent's words ([AI agents](ai-agent.md)). Tried with stand-ins only.
- **A file attached to a draft** is given to an AI agent by its name alone, never its place on your disk ([AI agents](ai-agent.md)). Tried with stand-ins only.
- **A date typed on a phone** keeps every digit, with its dashes or without, and asks for the keys of a date; in **Supplies ▸ Inventory**, "31102028" is a day and "102028" a month. Tried with stand-ins only.
- **A date of a medicine or a prescription that is no day** is refused when you save, and the form says which one; it used to be left out without a word. Tried with stand-ins only.
- **New routine**, and **New ▸ A routine**, open a card for a routine of your own ([Tasks](tasks.md#routines)). Tried with stand-ins only.
- **On a phone, the side menu closes** before the form that **New** opens. Tried with stand-ins only.
- **Encrypted mail (OpenPGP)**: a hardening of its library and of how an encrypted block is found in a message. Your keys, and the messages you already have, open as before. Tried with stand-ins only.
- **“Encrypted”** is said under a message only when it was encrypted, never of one that is only signed or plain inside an OpenPGP envelope, which your AI agents may then read as any other message; the words written before and after an encrypted block are shown with it. A hardening. Tried with stand-ins only.
- **A capture with a damaged page** says so, and offers to take that page again. Tried with stand-ins only.
- **A budget's planned line** whose date is emptied keeps its own day. Tried with stand-ins only.
- **On a phone, the first long press** on a cell of the inventory being written offers “Paste”. Tried with stand-ins only.
- **An hour half typed on a computer** (“204”) is refused in words, never completed, in the forms that close at once: a time for you moved, a meal or a night that day, “Do at…”; the same in a mail filter, a rotation, a client's record and a task's own office hours. Tried with stand-ins only.
- **The place of a meeting with guests**, when it is a contact you keep from your AI agents, is no longer given to them in your agenda, your day or a project's page ([AI agents](ai-agent.md)). Tried with stand-ins only.
- **New supplies typed one after another in the inventory** no longer wait for each other: the last row is empty as soon as you press Enter, and one that is refused stays in its own row, with its words. Tried with stand-ins only.
- **The inventory on a phone**: its fields line up from one supply to the next and stay in place, and a drag that starts on a field or on a column's name moves the table. Tried with stand-ins only.
- **An hour typed on a phone** (a dose taken, a take, a night, a journey, a task, a setting) keeps the digits you type; one half typed (“20:4”) is never completed by guess: it is refused in words, and the hour kept before it stays. Tried with stand-ins only.
- **On a touch screen, no tip stays** over a button: a long press still says its name, for a moment. A long message above the phone's status line is shown whole. Tried with stand-ins only.
- **A supply or a client made from New** is said made, no longer “Undone.”. Tried with stand-ins only.
- **A box's code typed by hand** waits for no confirmation, unless its lot may have run into what follows it; what is read from a picture is still confirmed. Tried with stand-ins only.
- **A new routine** offers no other routine under its title: Enter makes the one you typed. Tried with stand-ins only.
- **A letter changed elsewhere while you write it**, by an AI agent or another device, is never written over: your text is kept as a new draft beside it, and Sioul says so. What an AI agent takes off a letter comes back whole with **Undo** ([Writing a letter](papers.md#writing-a-letter)). Tried with stand-ins only.
- **Several boxes ticked in a row on the list card** of the phone's home screen are all kept. Tried with stand-ins only.
- **Several boxes at once**: a code pasted in a box's field is asked about before anything is written, and a box that waited after a cut writes nothing over what you corrected since in the list. Tried with stand-ins only.
- **AI agents and what you keep from them**: a task given to a contact kept from agents no longer names them in the lists nor in the task, a letter's file is told by its name alone, and a client opened to agents again opens those joined into it. Tried with stand-ins only.
- **A bookmark changed while its removal arrives from another device** keeps its file and its captures, and a capture you took out stays out. Tried with stand-ins only.
- **An invoice whose service gives no file** is asked for again after four weeks, or when it changes, no longer at every refresh. Tried with stand-ins only.
- **An extension's refresh** no longer stops by chance, said too long or too large, when it reads much: it goes on where it was. Tried with stand-ins only.
- **Whether a task can be done now** is decided in one place, for the Now page, the plan, the rules and the agents: **What to do meanwhile?**, Free time and what you want to do no longer offer a task out of its hours, put off for today, or whose office is closed ([Tasks](tasks.md#in-the-background)). An AI agent is told the reason, and when the task comes back. Tried with stand-ins only.
- **A task that waits** waits for all it was said to wait for: a delay under a day keeps a rule from closing or setting the task aside, and of two delays for the same wait, the longer one holds ([Tasks](tasks.md)). Tried with stand-ins only.
- **The late-payment rate on French invoices** to businesses is 12.90 % for the first half of 2027, from the ECB's rate of 23 December 2026: version 0.7.1 prints 12.65 %, unless you wrote your own rate. **Settings ▸ Invoices** says which rate an empty field prints, and until when ([Time and invoices](time.md)).
- **A file a site offers can go to a client's file**: the card that asks where it goes has you choose the client, then the folder, and Undo takes it out ([Sites](sites.md#downloads)). Tried with stand-ins only.
- **An hour that does not read**, as 2077 on a task, stays as typed with the reason under it: version 0.7.1 erases it. Tried with stand-ins only.
- **On a phone, the first long press on a field** opens its menu, with Paste, above the keyboard. Tried with stand-ins only.
- **Formatting above what you write**: bold, italic, strikethrough, lists with bullets, numbers or boxes to tick, a link and headings, one press each, in notes, tasks, events, mail, letters and signatures ([Formatting a text](notes.md#formatting-a-text)). Tried with stand-ins only, not yet on a phone.
- **An AI agent writes a task's or an event's notes whole**, with as many lists as they hold; what was ticked stays ticked, it says which items it took out, and a code or a link the notes hide from it stays where it is ([An AI agent](ai-agent.md)). Tried with stand-ins only.
- **The chores Sioul offers are sorted anew**: hand laundry is apart from machine laundry, and the everyday cleaning (vacuum or sweep, dishes, bins…) is apart from the deep cleaning, where the toilet, floors, shower, fridge, windows, and the descaling or cleaning of the coffee machine, washing machine, dishwasher and dryer each come back at their own rhythm. A search looks in the groups and the steps too, and unfolds the list. A chore you already took stays as it is ([Tasks](tasks.md)). Tried with stand-ins only.
- **Each step of a chore is timed on its own**: a small clock on the step's row starts and stops its timer, and step by step offers **Time this step**. The chore's time is its steps' with its own; the wait between two steps is never counted. Steps ticked without a timer, when others were timed, count the length you gave them, marked estimated. **Time spent** after **Done** is the exact total of that time; for a task done once, it is that day's, and the days before are never changed, nor is time already on an invoice. Marking a chore done in any way stops its timer and opens its steps for the next time. Tried with stand-ins only.
- **Plan one run of a chore**: **Plan…**, on its row at rest or its card, or a press on the grey line under one of today's, says what this time is for and the evening it must be done by, both optional, never an hour. Sioul says before when to begin, and what becomes of the usual run. A run begun stays open past midnight, and **Not today** keeps one whose evening is still to come. Suggested chores say the day of their first run, spread over their own rhythm; once added, **Another day…** changes it. **Spread out** does it for those already added, and leaves the days you chose. Tried with stand-ins only.
- **Expired medicines go back to the pharmacy.** The day after a box's expiry date, if it still holds something, Sioul makes one task, "Take expired medicines back to a pharmacy", with a line for each box; the next box that expires joins it. Once the task is done, its boxes are counted at zero, with Undo; if you ticked some lines, only those boxes are. Each has its switch on the Rules page. Tried with stand-ins only.
- **A file saved from a site just before Sioul quits** is never lost: one that could not reach its place goes to Downloads at the next start, and Sioul says so. Tried with stand-ins only.
- **A dose reminder Android refused to show**, because Sioul's notifications or its "Doses" channel are off, is shown once you allow them, and your other devices no longer take it for shown. Tried with stand-ins only.
- **Two doses due at the same time on a phone** each make their sound, one after the other. Tried with stand-ins only.
- **A nap ended in the minute it began** lasts no time: version 0.7.1 counts a day in bed. One noted that way reads right again. Tried with stand-ins only.
- **Two payments of the same amount**, at most a day apart, both stay when an extension brings an account you also fill from exports: version 0.7.1 can leave the second out. Tried with stand-ins only.
- **Important, normal, can wait**: one word on a task orders it, with no date and no hour to give. Important comes before the others, except what would miss its date; what can wait comes after all that can be done now, even started or with its date passed. Said on the task's card, in its row's menu with Undo, or for several at once; the number another program wrote is kept until you choose another word. Tried with stand-ins only.
- **The day's order by hand**: on The day, drag a task by its grip, press Alt+Up or Alt+Down, or choose Earlier or Later in its menu: the day lays the same tasks in that order and the hours follow, for today, on every device, with Undo. On the hours, a drag changes the order and no longer pins; "Do at…" pins. Tried with stand-ins only.
- **A medicine's box gets its name**: the code of a box sold in France, scanned or typed, gives the medicine's name on your device, from the public list "Base de données publique des médicaments", and how many the box holds when its label says it clearly; the list is renewed once a month, and no box's code is sent ([Supplies](supplies.md#a-medicines-boxes)). Tried with stand-ins only.
- **On a phone held sideways, the field you type in stays in view** above the keyboard in every form: the title, then the buttons, give way, and the buttons come back at the form's end. Where a form's buttons scroll with its fields, they come into view with the field when there is room for both. Tried with stand-ins only.
- **An event's end you typed is kept** when you correct its start; an end before the start is refused with the reason, where version 0.7.1 saved another one or dropped it. Tried with stand-ins only.
- **Pressing an event's hours again closes their panel**: version 0.7.1 opened it again on the old hours. Tried with stand-ins only.
- **New agenda…** is in Agenda ⚙ from the first start, with no account and no task list. Tried with stand-ins only.
- **A task's hour that does not read** is still there, with its reason, when you open its date again; the reason leaves the bottom of the window once the hour is right or emptied. Tried with stand-ins only.
- **Clients: your own kinds of record say what they hold.** A record of a kind you made shows its first fields on the client's page, where it showed only its day. In **Folders and records…**, the arrow at the end of a field's row opens its settings: what it holds, its unit, whether the record's line shows it, its place, its choices renamed, removed or brought back. A kind of record moves too, and you choose the one **Write the session** opens. Tried with stand-ins only.
- **Clients: say what is about health.** In **Folders and records…**, a folder, a kind of record or a field can be marked **Health**; in a client's file, a note or a record by its form, an attachment by its **⋮**. What is marked says so on its line, and the invoices you issue to that client are kept from AI agents until you let them into your clients' files. **⚙** then asks whether yours is a health profession bound by secrecy. What leaves a folder marked **Health** stays so, and taking a mark off a folder, a kind or a field first says what that changes. After **Care practice**, Sioul shows the protections it proposes, each off until you turn it on. Tried with stand-ins only.
- **Android: a client's file stays out of the overview of apps.** While something of it is on the screen, the overview shows Sioul's icon and name, not its picture (Android 13 and later), as it does for your health. Tried with stand-ins only.
- **Clients: taking a record's Health mark off never goes over a change you have not seen.** When you take its **Health** mark off and it was changed elsewhere meanwhile, nothing is written: what you typed stays, the rest shows what arrived, and **Health** is ticked again for you to decide. Switching **Clients' files** on again in **Settings ▸ Sharing** says first whose version stands, and that what you removed here comes back if your other devices still hold it; an AI agent can switch it off, no longer on. Tried with stand-ins only.
- **Clients: what you link to a client shows on their page.** **Link to…** a client, from a message, a task, a note, a letter or an appointment, now shows on that client's page as on the thing itself, and **Undo this link** takes it away from both, with **Undo**. The links you made before show there too. Tried with stand-ins only.
- **Clients: write a session on any past day.** On a client's page, **⋮** on an appointment that is over writes its session, each time of a repeating one apart, or opens the one written. A record shows its appointment, and the appointment's card its record. Descriptions, notes and records have the formatting bar above them. Tried with stand-ins only.
- **Rules: a client's session to write.** A new preset, there once you have a kind of record that appointments make, tells you **Write the session** once when a client's appointment is over and nothing is written on it; it is on, and you can turn it off. It names neither the client nor the appointment. Tried with stand-ins only.
- **AI agents: a client kept from them keeps their mail too.** When a client is kept from AI agents, no tool gives them mail from or to that client's addresses, nor a message Sioul wrote to send one of their invoices, from now on, nor what you or a rule made of such mail: a task, an event, a note. What is left out is counted, without a name. When a client's file does not open, every contact is kept, and the **Clients** page and the agent's answer say so. Tried with stand-ins only.
- **A note you move or rename stays tied to your clients** even when Sioul stops just after, or when your clients' files are not open yet: it follows at the next start. Tried with stand-ins only.
- **Clients: empty a folder you removed, in one press.** In **Folders and records…**, a folder you removed says how many notes and attachments it still holds, and in how many clients' files. **Move them all** puts them in another folder, or in none, with one **Undo**; what could not be moved is said. Tried with stand-ins only.
- **People an extension brings as your clients can be refused all at once.** In **Settings ▸ Extensions**, under the set, **They are not my clients** takes them out of your clients; their contact cards stay. Those you keep something about, or who have an invoice, stay, and the line says how many. **They are my clients** brings them back. Tried with stand-ins only.
- **Clients: once a year, the files past their time.** If you set how long you keep a client's file, the **Clients** page says once a year how many archived clients are past it, and shows them in one press. It names nobody there, and erases nothing by itself. Tried with stand-ins only.
- **Files in a client's file**: one Sioul downloaded from a site keeps the system's “from the Internet” mark when you open or save it (Windows, macOS); a file over 1 GB is refused in words; one over 64 MB says that it stays on this device; one that could not be written whole leaves nothing behind. Tried with stand-ins only.
- **Clients: a record takes what it used out of your stock.** In **Folders and records…**, add a field **Supplies used** to a kind of record: in the record, choose each supply and how many, in its own unit, and saving takes them out of your stock. Changing or removing the record, or **Undo**, puts the stock right. A stock that goes under zero is said, never refused. The supply's history says **for a client's record**, without a name, and opens it. **Count** gives a line for each supply. Tried with stand-ins only.
- **Clients: a record shows attachments.** A field **Attachments** holds some of the client's attachments, chosen among those there or added from the record, and each opens from it. When you remove an attachment, Sioul says how many records show it. Tried with stand-ins only.

## Systems {#systems}

| System | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Linux (AppImage, Flatpak) | yes | yes | in daily use, on one computer (Fedora) | — |
| Android 9 and later (an APK) | yes | yes | in daily use, on one phone (Android 16) | — |
| Windows 10 and 11 | yes | yes | run by a person on Windows 10 since late November 2026, with the Planity and Skolengo extensions, a Yahoo mailbox and Claude Desktop; the problems met are in [GitHub's issues](https://github.com/aurelienpierre/sioul/issues?q=is%3Aissue+Windows) | tested by GitHub each night, built and tested whole before each release |
| macOS 13 and later | yes | yes | not yet run by a person | tested by GitHub each night, built and tested whole before each release |
| iPhone and iPad | no | no | — | — |

On a phone, some parts of Sioul are missing or different: sites gather no notifications and get no camera, microphone or security key, scanned letters are not read, attachments are not checked by an antivirus, Bitwarden cannot be unlocked with a security key, and what Sioul keeps is sealed on the phone's disk only when you choose it. Each limit, system by system: [Platform limits](compatibility.md#platform-limits).

## Mail and the Porch {#mail}

| Part | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Mail by IMAP and SMTP, the [Porch](porch.md), each sender checked | yes | yes | a mailbox at Murena, in daily use since 4 October 2026 | GreenMail, a test server |
| Gmail and Google Workspace (app password, or signing in with Google with a key of your own) | yes | yes | a Gmail mailbox with an app password, in daily use; never signed in with Google | signing in with Google |
| Outlook.com and Microsoft 365, signed in on Microsoft's page | yes | yes | no | its sign-in, IMAP and SMTP |
| Yahoo Mail, with an app password | yes | yes | a Yahoo mailbox on Windows, December 2026, until Yahoo refused its app password and offered no new one ([issue 7](https://github.com/aurelienpierre/sioul/issues/7)) | its servers and its refusals |
| iCloud Mail, with an app password | yes | yes, without saying where it is made | no | its refusals |
| Proton Mail through its Bridge | not supported | — | no | no |
| [Your own spam filter](mail.md#your-own-spam-filter), trained on a computer | yes | yes | measured on a real mailbox | invented mail in the tests |
| The same filter trained on a phone or a tablet | yes | yes | unknown: whether it ran on a phone is not on record | the tests |
| [Encrypted mail](mail.md#signing-and-encrypting) (OpenPGP) | yes | yes | GnuPG 2.4, both ways | — |
| OpenPGP key on a security key, on a computer | yes | yes | a YubiKey 5 on Linux (8 October 2026); not on Windows or macOS | — |
| OpenPGP key on a security key, on a phone (NFC or USB-C) | yes | yes | no | a stand-in card |
| Attachments checked by the antivirus | yes | yes | Linux, with and without ClamAV; never run on Windows | — |
| [Paper letters](papers.md) read from their scans (OCR) | yes, on computers | yes | Tesseract, by hand, on a French letter | — |
| [A paper letter's sender, address, subject, dates and amount](papers.md#correct) put right | yes | no | no | the tests |
| Forged mail kept apart, under **Forged** | yes | yes | unknown | the tests |

## Tasks, agenda, contacts and notes {#tasks-agenda}

| Part | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Tasks](tasks.md) and the plan, with steps, waits and ties, on CalDAV | yes | yes | Murena (Nextcloud), in daily use since 4 October 2026 | Radicale |
| [Agenda](agenda.md): events on CalDAV, time kept around them | yes | yes | Murena (Nextcloud), in daily use since 4 October 2026 | Radicale |
| A calendar subscribed by its address (a school's, holidays) | yes | yes | no real address yet | redirects, refusals, Moodle's answers |
| Inviting people, sharing an agenda and your availability, a child's events | yes | yes | one meeting from a Nextcloud calendar (Murena) to three addresses at two other providers (10 December 2026): the server told each guest, each invitation arrived in an inbox and showed in Sioul as one, and each answer left from its guest's address; the answers' way back into the organiser's copy was not checked. Sharing an agenda and your availability: no | stand-ins of servers |
| Agendas at a glance, in one table | yes | yes | in use on one computer (December 2026) | — |
| Google calendars, contacts and Tasks | yes | yes | no | Google's Calendar API and Google Tasks |
| [Contacts](contacts.md) on CardDAV, and the map | yes | yes | Murena (Nextcloud), in daily use | Radicale |
| [Notes](notes.md), beside Obsidian and Nextcloud Notes | yes | yes | in daily use on a computer and a phone | files written as each program writes them |
| A note's checklist ticked while it is read | yes | yes | unknown | — |
| [Routines](tasks.md#routines), and hours for household chores | yes | yes | unknown | the tests |
| [The day](tasks.md#the-day), a page a day in your notes | yes | yes | unknown | the tests |
| Journeys, places with their hours, [daylight and dry weather](tasks.md#in-daylight-in-dry-weather) | yes | yes | unknown | the tests |
| [Free together](agenda.md#free-together), Find a time, and a custody rotation | yes | yes | unknown | stand-ins of servers |
| Everything you keep opens on one side card, where a change made elsewhere is never written over | yes | yes | unknown | the tests |

## Your time, your devices, your attention {#attention}

| Part | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Hours](hours.md): work, your admin, leisure, meals, sleep | yes | yes | in daily use | — |
| [What reaches you](notifications.md), said in sentences, with a list of exceptions | yes | yes | unknown | — |
| [Do not disturb](notifications.md#do-not-disturb-on-every-device) on every device | yes | yes | from a computer to an Android phone (7 and 8 October 2026) | — |
| Do-not-disturb by its reasons, and series paused on holidays, kept as rules alike on every device | yes | yes | unknown | the tests |
| [Free time and Too much](pauses.md) (until 15 December 2026, Pause) | yes | yes | unknown; the phone's tile never tried | — |
| [Sleep noted](health.md#sleep-noted), shown to a doctor in large type | yes | yes, without the night a watch measured | unknown | the tests |
| On a phone, one quiet card while a meal, a nap or the night is at its time ([Health](health.md#going-to-bed-getting-up)) | yes | yes | unknown | the tests |
| [Calls](calls.md) screened on an Android phone | yes | yes | not yet on a phone | Java checks on a computer |
| Other apps' notifications held on an Android phone | yes | yes | on a phone (8 October 2026) | — |
| [Texts](texts.md) read on a computer | yes | yes | unknown | — |
| A text answered or a picture message sent from a computer, through the phone | yes | yes | never | — |
| A morning alarm that rings on one device only | yes | yes | unknown | — |
| [Sharing between your devices](sharing.md), through a folder your sync app carries | yes | yes | between a computer and a phone, in daily use; Murena's eDrive on a phone | a simulator of sync apps |
| Sharing kept in step with a Nextcloud by Sioul itself | yes | yes | not on a real server | the tests |
| What Sioul keeps on a computer, sealed on its disk | yes | yes | in daily use on one Linux computer since 28 November 2026 | — |
| The same on a phone or a tablet, when you choose it | yes | yes | not yet in use on a phone | a bench shaped like a phone's, in the tests |

## Money, work and papers {#money}

| Part | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Budgets](budgets.md), bank accounts and your bank's exports | yes | yes | unknown | the tests |
| [Projects, time and invoices](time.md), with Factur-X | yes | yes | unknown | each country's invoices checked by an outside validator (Mustang) in the tests |
| Clients as things of their own, sealed on a computer's disk | yes | yes, without the [Clients page and the files](client-files.md) | unknown | — |
| [Papers](papers.md), and their renewals | yes | yes | unknown | — |
| [Supplies](supplies.md), and tasks made from a shop's mail | yes | yes | unknown | — |
| A supply's items (each lot or box that came in), its code read from an image or a phone's camera | yes | yes | unknown | the tests |
| Supplies counted across the people of an event (**Prepare…**), and the **Inventory** tab | yes | yes | unknown | the tests |
| A letter with attachments, and [a PDF form](papers.md#pdf-forms) filled and signed | yes | yes | unknown | the tests |
| Invoices from an accounting service, through an extension | yes | yes | no: no such extension is in the list yet | the tests |

## Rules {#rules}

| Part | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Rules](rules.md): one table of "when this happens, do that", starting from messages, calls, texts, tasks, appointments, notes, contacts, papers, letters, contracts, sites, money movements, invoices, supplies, the clock, bookmarks and projects | yes | yes (in 0.1.0, each place had its own) | unknown: the rules run on one Linux computer since 10 December 2026, with no trial on record | the tests |
| [Rules acting on a message on its server](rules.md#on-the-server): move, archive, spam, mark read, flag, keyword, trash | yes | yes | no trial on record; on that computer, Mail's filters stay filters until every device that shares the rules runs 0.4.0 | the tests |
| [An automatic reply](rules.md#on-the-server) (RFC 3834), off until you turn it on | yes | yes | no | the tests |
| An AI agent's rules: saved off, within projects open to agents, never changing what reaches you | yes | yes | no | the MCP server's tests |

## Sites, logins and agents {#sites}

| Part | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| [Sites](sites.md) on a computer, logged in once | yes | yes | Proton Mail's web app, in use | a test page that keeps its login |
| Calls and security keys inside sites | yes | yes | a security key, a YubiKey 5, on Linux, in one site and for a Bitwarden vault; no call | sharing a screen, on a test page |
| Sites on a phone, in a screen of Sioul's own or in your browser | yes | yes | unknown | — |
| Logins from Bitwarden, on a computer | yes | yes | a real vault, in daily use (6 October 2026) | Bitwarden's own test values |
| Bitwarden unlocked with a security key on a phone | no | no | — | — |
| [Bookmarks](bookmarks.md), pages and lists captured, on a computer | yes | yes | unknown | the tests |
| [An AI agent](ai-agent.md) (`sioul mcp`) inside Claude Code, on Linux | yes | yes | connection tested (10 November 2026); whole workflow: in daily use since, on one Linux computer. That a closed project leaves nothing in any answer, and that codes and account numbers stay masked, was never checked as a trial on real data | the MCP server's tests |
| The same inside Claude Desktop on Windows | yes | yes | connection tested (8 December 2026: its tools listed, a read-only tool answered). A session that set Sioul up through it found settings an agent could not change ([issue 3](https://github.com/aurelienpierre/sioul/issues/3), tools added in 0.2.6); whole workflow since: not tested | — |
| The same inside Claude Desktop on macOS, or another MCP client | yes | yes | not tried | — |
| [GitHub](for-developers.md)'s issues and pull requests as tasks, through its extension | yes | yes | not with GitHub itself; the extension is in the list since 14 December 2026 | a GitHub in memory, with the extension's real file |

## Extensions {#extensions}

Extensions are independent and unofficial: neither Planity nor any school platform makes, endorses or supports them, and a change on the service's side can stop one. [Extensions](settings.md#extensions)

| Part | In main | In 0.7.1 | Tried for real | Stand-ins only |
|---|---|---|---|---|
| Extensions, offered by a list trusted by its origin, the extensions' repository on GitHub (signed by hand until December 2026) | yes | yes | the signed list read and checked, on a computer and a phone; the list by its origin: unknown | the origin, redirects, hashes and serials against a stand-in of the web |
| Planity appointments and clients (Planity 0.2.5) | yes | yes | a real Planity Pro account, on Linux, Windows and Android, daily since 26 November 2026; Planity 0.2.5 on the phone since 8 December 2026 | recorded answers |
| A Planity appointment tied to its client's card | yes | yes | unknown | — |
| Skolengo timetable (since Skolengo 0.1.0) | yes | yes | a real school platform, on Android and Windows, December 2026, no problem reported | recorded answers |
| Skolengo's whole school year and its holidays, cancelled events kept (Skolengo 0.2.0) | yes | yes | unknown | recorded answers, and the Ministry's real answers for two académies |
| A Garmin watch's readings into Health (Garmin 0.1.2) | yes | yes | connected with a real key (29 December 2026); a morning's reading: not on record | invented answers |
| A bank's or a payment service's account lines, through an extension | yes | yes | no: no such extension is in the list yet | the tests |
- **An appointment cancelled, and the tasks that prepare it**: one kept in two calendars counts as cancelled once neither copy stands, and an appointment whose file can't be read for a moment is not taken for a deleted one. Tried with stand-ins only.
- **A task with a date goes before the chores without one**, in the hours they share, once its last day to start has come, or when they would make it late ([Tasks](tasks.md)). Tried with stand-ins only.
- **A reminder you set on an event** comes whoever's agenda the event is in, and the agendas that now count as someone else's are named once, with the way back ([Agenda](agenda.md#several-agendas)). Tried with stand-ins only.
- **Settings that can't be read when Sioul starts** hide the titles of events outside the window and keep every agenda from being written, until they can be read. Tried with stand-ins only.
- **The wind counts in your bike rides**: the day's plan gives a ride more time with the wind in your face, a ride home a little less with it at your back, and says so; a time you said yourself is never changed ([Tasks](tasks.md#the-day)). Tried with stand-ins only.

## Not built {#not-built}

Among what people ask for most, not in main: quotes, bank statements read from their PDF files, currency conversion, France's accounting reports, electronic invoices sent through an approved platform (needed in France before September 2027), sending mail later, exporting `.ics` files, changing the title or place of one time of a repeating event, a contact's photo changed in Sioul, Microsoft's calendars and contacts, filing a site's page into a project, a task split into steps by AI, the AI companion, iPhone and iPad. Each with its reasons: [the roadmap](../dev/roadmap.md).
