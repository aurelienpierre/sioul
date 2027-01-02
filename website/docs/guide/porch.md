---
description: The Porch, where new mail waits in Sioul - checked, sorted into lanes by who wrote and why, and shown in your hours; the codes and links you just asked for, at once.
---

# The Porch

## In short {#in-short}

The Porch is where new mail from every address waits until you look. Before anything is shown, Sioul checks each message, genuine or forged, and sorts it into a lane by who wrote it and what it is for: people you know, someone new waiting in the screener, a project, newsletters, what is set aside. It opens in the hours you choose and stays quiet outside them, while the codes and links you just asked a site for come at once. Each new thing is a row you can mark read or dismiss, on every device at once. Nothing is counted at you, and nothing is deleted.

<figure markdown="span">
  [![The Porch in working hours. At the top, the button Show all mail here, now, and at the right "Open until 17:00.", its ? and its settings; then its sections, each a heading in the accent, its arrow before its words and its "?" after them, its rows on one surface: Right now, a confirmation link and a code from verified senders, each with its shield, the code with Copy; a project's mail, Fernhill Library — website, two messages; From yourself, one; From people you know, two; then the heading Sites; each message with who sent it, its subject and its time, then a tick (Mark read), ✕ (Dismiss) and, for mail, its ⋮.](../assets/screens/porch.png){ loading=lazy }](../assets/screens/porch.png "Open the picture at full size")
  <figcaption>Codes on top, then each section, a row per new thing.</figcaption>
</figure>

## Protected by default {#what-is-protected}

Without any setting:

- **Each message is checked before it is shown.** A forged one is set aside first, whatever your lists say, even when it claims to come from someone you marked safe. So is one borrowing a bank's or a public service's name, unless it comes from someone you know: their mail keeps the name it uses, once it is proven theirs ([The lanes](#the-lanes)).
- **A stranger's first message waits in the screener** until you let them in. A message that nothing proves comes from its address is treated as a stranger's, whatever address it shows ([Letting someone in](#letting-someone-in)).
- **A fake "your code" message is set aside**, and a code from a sender that is only not verified comes with a warning ([Codes and links](#codes-and-links-come-at-once)).
- **Spam verdicts never touch the people you know**, your codes or your projects' mail ([Spam, and your own filter](#spam-and-your-own-filter)).
- **Nothing is deleted, and closing the Porch marks nothing read** ([Done for now](#done-for-now)). Senders you blocked never appear.

## When it opens {#when-it-opens}

- **In your hours** (your working hours and your hours for your admin; leisure never opens it), the Porch's ⚙ at its top says until when, on hover and to a screen reader: "Open until 17:00." in your working hours, "Admin time until 12:00: offices, bills, letters." in your hours for your admin. Then it shows what came, sorted into lanes.
- **Outside your hours**, the status line's door says what the time is for, and until when ("Leisure until 19:30"; the Porch no longer says it a second time), and the Porch shows only what may reach you then: the codes you asked for, what you send yourself, and the mail of the circles you let come at that time (your Always through people and your safe senders, unless you changed it). Of the rest of your mail, nothing: no counts, no names. Your doses of the day still show (below). **Show all mail here, now** stays possible, quietly ([below](#real-time)). Meanwhile, what comes is checked and sorted.
- **After a pause**, the Porch rests until your next hours for your admin (else your next working hours, else the next morning): it says when it opens, and shows only the codes you asked for until then, unless you press **Show all mail here, now** ([Pauses](pauses.md#coming-back)).
- **Without any hours set**, the Porch is always open.

Which mail comes when follows who wrote, as the choice of each circle says (your Always through people, your safe senders, your contacts, the restricted, everyone else; the blocked never), and what each address is for: work, your admin, leisure. See [What reaches you, and when](notifications.md#by-person) and [Hours](hours.md).

Mail keeps arriving in the background all the while. The Porch only decides when it is shown, and when it is told ([below](#new-mail-told-at-its-times)).

## Codes and links come at once {#codes-and-links-come-at-once}

One-time codes, temporary passwords, password resets, sign-in links and links to confirm an address come from something you just asked a site for, and they expire. So Sioul shows them at once, whatever the hour, even when they come from a site's automatic address (no-reply…), and tells them at once: no setting holds one back, by mail or by text, on your phone and on your computers alike. While you sleep, a code by mail makes a notification only when its sender is proven and you already deal with them: anyone can ask a site to send you a code at three in the morning. The others, a new site's first code among them, wait for you on the Porch without a sound. On your phone, a code by mail comes when Sioul next fetches your mail there: in the background every fifteen minutes at most, sooner while Sioul is open; with **Fetch mail every two minutes after an unlock, for a code you are waiting for** turned on (Settings ▸ Devices ▸ this phone's card ▸ Do not disturb on this phone; off unless you turn it on, as it costs battery and data), every two minutes for ten minutes after you unlock it, while you use it; your mail app's own notification may come first. A code texted into a conversation whose notification Sioul already holds (an earlier text of the same sender, waiting for its time) comes too: while you use your phone, Sioul looks again at what it holds when a text arrives, when you unlock it and once a minute (from Android 11; on Android 9 and 10 it waits with its conversation). A code texted by a number you blocked is held as every text of theirs, whatever it says. Each code shows:

- on a computer, one notification, without sound, with the code, a button to copy it (on Linux), and how long it stays valid; a click on it opens its message; it stays until the code is copied, expires or its message is read;
- on Android, one notification to act on, with **Copy the code** and **Open the message**; on the lock screen its title alone, never the code, whatever the phone's own setting, and **Copy the code** only once the phone is unlocked; it goes once the code is copied, expires or its message is read;
- its row on top of the Porch, in **Right now**, with **Copy**; on Android, on Sioul's card on your home screen too;
- **a code by text** comes on your phone as your texting app shows it, at once, whoever sent it, a short number included; when one of Sioul's own do-not-disturb modes keeps that app silent (your sleep, a pause, Free time, Sioul's do-not-disturb), Sioul rings once with a notification of its own, with the code and **Copy the code**, the lock screen showing only who sent it (once every two minutes for the same sender: the next ones come silent, in the shade); under your phone's own do-not-disturb alone, nothing of Sioul's sounds. Each of your computers says at once that a code came to your phone; its notice does not carry the code, though when your texts go to your computers the text itself reaches the Texts page later (three hours later from Android 16).

Nothing else opens with it. Once it has expired, it is hidden, and the message goes to its lane. It expires when the message says, else when its kind usually does: a code after 30 minutes, a sign-in link after an hour, a password reset after two hours, a link to confirm an address after a day, a temporary password after a week.

Many sites send their codes and links through the same services as their newsletters, with the same headers. They still come at once. Sioul looks for the code in their subject and at the top of their text, where a site puts what you asked for: a newsletter's article about passwords stays a newsletter.

Fake "your code" messages are a common phishing trick. A forged one is set aside, even when it carries a newsletter's headers; so is one whose name borrows a brand its address does not belong to. Either still says at once that a code came, from its address, never the code: open it in Forged only if you just asked that site for one. One from a sender that is only *not verified* still comes, with a warning: use it only if you just asked that site for it.

## New mail, told at its times {#new-mail-told-at-its-times}

When mail your circles let through now arrives at an address for what now is for, one quiet notification says it, for the whole batch: "Two e-mails", and the first senders with their subjects: "Nimbus Hosting, Your invoice · Alice, Dinner on Friday". Each message it names, three at most, has its own button, which opens that message ("Open" when it names one message); a click on the notification, or a tap on a phone, opens the first. On Windows it comes from Sioul's icon in the tray, without those buttons, and a click opens the first message; on macOS it has no button, and a click brings Sioul forward. On a computer it leaves after a few minutes, and comes only while you are at the computer, never during a pause or do-not-disturb: the Porch keeps the mail ([What reaches you](notifications.md#to-know-or-to-do)).

- **What waited** (mail that came outside its circle's times, while you slept or paused, or to an address for another time: a safe colleague's mail to your work address in the evening shows on the Porch, untold) is told once, when its time comes: "The Porch opens: three e-mails wait for you." Mail that came while your device was off or fetched nothing, fetched later, is told the same way, never as new.
- **Never** for codes (they have their own, above), mail set aside, what your own spam filter flagged or moved (it waits in **Spam**, [below](#spam-and-your-own-filter)), blocked senders, your less important addresses, what you send yourself, newsletters unless you include them, or mail you already read elsewhere. Nothing while you sleep or pause.
- **No sound**, but on a phone for a batch with someone Always through in it, while Sioul's do-not-disturb holds. With a phone and a computer, only the one you used last tells (once you said [what each device is for](hours.md#what-each-device-is-for), what is not for it waits, and comes on a device it is for once you pick that one up), and the other does not tell again what it told, once your sharing has carried it: a message told on one just before the other fetches it may still come on both. On Android's lock screen, the notification says how many e-mails came, not who wrote.

Settings ▸ What reaches you, as exceptions of Sioul's own notices: new mail is told unless an exception says **New mail: never told**, and newsletters are not unless one says **Newsletters and mailing lists: told as other mail is** ([Your exceptions](notifications.md#your-exceptions)).

## The lanes {#the-lanes}

Each message goes to the first lane that takes it, in this order. Three of them appear only once you set something up, as their rows say.

| Lane | What it holds |
|---|---|
| **Forged** | Mail that is not from who it claims to be: its own domain says it did not send it, or it uses the name of a brand, a public service, your mail host or your own domain from elsewhere ([below](#forged-mail)). Folded, never counted, never told. Nothing is deleted. |
| **Spam** | A stranger's mail your provider calls spam, what your own spam filter flagged or moved into the Junk folder, and blocked senders ([below](#spam-and-your-own-filter)). One section, folded near the bottom, without a count, never notified. Nothing is deleted. A spam row's subject is struck through; a row your filter only doubts keeps its word. No buttons: if one is not spam, **Legitimate** in its menu (⋮) puts it back in its lane for good, on every device. |
| **Hostile, set aside** | Only for an address you protect against harassment ([below](#a-public-address-protected)): insults, harassment, threats. Their words stay hidden. |
| **Right now** | Codes and links you just asked a site for, above. |
| **One lane per project** | Mail that matches the project's routes, or that answers in a conversation of the project from someone of that conversation. From someone else, such an answer keeps its own lane, and why it is here says "cites a conversation of the project …". See [Projects](projects.md). |
| **Your public address** | Only for an address you protect: mail from someone you have not let in, read first and sorted by topic, work first. |
| **Less important accounts** | Only once you rank an address below the others ([below](#some-addresses-first-others-last)): its mail, such as social networks or notifications you read now and then, folded at the bottom. |
| **Filed: newsletters and notifications** | Mailing lists, newsletters and automatic senders (no-reply…). Folded. |
| **Someone new, in the screener** | A stranger: in none of your address books and on no list. Also any message that nothing proves comes from the address it shows. You let them in, or not. |
| **From people you know** | People in your address books, those you let in, and those on a list, by their own address or by their domain: putting a domain on a list was your choice, so its senders skip the screener and come at the times that list says, once their mail is proven to come from that domain (its signature or its DMARC check); unproven, it waits in the screener. |

**Senders you blocked** never appear on the Porch: their mail is set aside for good, never shown, never counted and never told. Nothing is deleted.

Mail you send yourself, from one of your addresses to another (a file sent from your phone), comes in its own section, **From yourself**, at any hour, never screened, when it is verified: a forged own address is a classic trick.

Each lane is a section of the Porch, with nothing written under its title. Its **?** says what it holds and how mail lands there; pressed (or tapped on a touch screen), it also shows what changes it, and where to change the rest.

### Letting someone in {#letting-someone-in}

A message in the screener has **Let this address in**: their next messages go to "From people you know".

Every message also has **How they reach you…**, in its menu (⋮), once it is open: the sender's sheet. First, one line says what decides for this sender now: "Safe, as the group Friends says." Then **Their list**: **As their groups say** (their own entry taken out of the lists: the groups on their contact card decide, else their address's domain), or one of four: **Safe**, **Your contacts**, **Restricted**, **Blocked** (set aside for good, never shown); **Always through**; and what reaches you from them at each time. A sender in none of your address books and on no list is a stranger, one of the circle Everyone else. The same lists, with patterns such as `*@example.org` and numbers, are in Settings ▸ What reaches you ▸ Who is in which circle, and what each circle does at each time under People, above it ([What reaches you](notifications.md#by-person)).

Forged mail is judged apart: a forged message is set aside whatever the lists say, even if it claims to come from someone you marked safe, and it is weighed as a stranger's.

## Spam, and your own filter {#spam-and-your-own-filter}

Only a stranger's mail is ever judged. Whoever judges it, your provider or Sioul's own filter, it never touches mail from someone you know (in your address books, on a list, let in), the codes and links you asked for, a project's mail, what you send yourself, or a message you said is not spam, on any of your devices. Forged mail, borrowed names and blocked senders are set aside before, as always. A message whose two usual checks both failed, so that nothing proves it comes from the address it shows, counts as a stranger's, whatever address it shows.

- **Your provider's word**: a stranger's message your provider marks as spam goes to **Spam**, unless Sioul proved its sender and you deal with its domain (you wrote to it, it is in your address books, your Sites or your contracts, you kept its mail or said **Not spam** to it): that mail takes its own lane, marked "Your provider marked it as spam.", and when your provider put it in its junk folder, Sioul brings it back as it arrives, with **Undo** ([what it does with proven mail](mail.md#your-own-spam-filter)). On the Porch, blocked senders and forged mail are set aside first, whatever anyone says; then no filter touches your own word (**Not spam**) nor the people you know; that proof outweighs your provider's word; and your provider's word sets a stranger's mail aside before your own filter is asked.
- **Your own filter**, once it has learned from your mail ([Mail, Your own spam filter](mail.md#your-own-spam-filter)), finds a stranger's message **probably spam** (from 95% unless you change it), **maybe spam** (from 50%), or **probably not spam**. What it does with each is yours to choose, in the Mail page's ⚙, under **Your own spam filter**:
    - **Move to spam**: as it arrives, the message goes into its address's Junk folder, on the server;
    - **Flag only**: it stays where it is, marked;
    - **Do nothing**: it goes to its lane, as any message.

    Until you choose, it flags what is probably spam or maybe spam, and does nothing with the rest.

What it flags or moves waits in **Spam** too, folded near the bottom of the Porch, without a count: never a notification for it, on any device, nor on the home screen on Android. Nothing there asks for your time: Sioul learns from what the filter caught as it is (what it moved or found probably spam, as spam; a maybe spam, not until you say), and you step in only when one is not spam: **Legitimate** in its menu (⋮) puts it back and teaches the filter.

<figure markdown="span">
  [![The Porch, further down: on the left, a last message from someone you know, then Sites, Money and Paper letters, each with one message and its button (Open, Open in Budgets, See the scan), "Filed: newsletters and notifications", folded, and "Someone new, in the screener" with one message; then Spam, opened, without a count: three strangers' messages without a button, each with only its ⋮, "Prize draws at winners.e…" ("You are this month's winner") and "Prize Department" ("Congratulations! You have won a cruise") with their subjects struck through, and between them "Print deals" ("Business cards, this week only") in its full ink; under them, Forged, folded, and Done for now. The first is open on the right, under its title "You are this month's winner": on the sender's line, "Prize draws at winners.example", an empty shield, the state "Spam" and the day it came; then a framed banner, "This message borrows the name example.", saying that its name says it is example but it comes from prize-draws.test, that example writes from example.invalid, and "Sioul set it aside; nothing was deleted."; then its text, a 500 EUR voucher to claim behind a link. Above it, Reply, Forward, Archive and ⋮; below it, Add, Link to…, Ties and Delete.](../assets/screens/porch-spam.png){ loading=lazy }](../assets/screens/porch-spam.png "Open the picture at full size")
  <figcaption>What your own filter flagged or moved.</figcaption>
</figure>

Each message there has its word, quiet ("probably spam", "maybe spam"), when its row is wide enough, and no button: its menu (⋮) begins with **Legitimate**, **Usurped** and **Spam**. Opened, the message shows its state after the sender's name ("Spam"); its card's ⋮ begins with the same three, and its full head holds them as one control, at the end of the topic line ([Mail, Legitimate, usurped or spam](mail.md#legitimate-usurped-or-spam)):

- **Legitimate**: back in its lane, for good, on every device, and the filter learns it is not spam; one the filter moved goes back to the inbox;
- **Usurped**: into the address's folder for usurped mail ([Forged mail](#forged-mail)); the filter learns nothing from it;
- **Spam**: into the Junk folder, or kept there, for good.

Each can be undone for ten seconds; the filter learns what you said at its next training, your word above its own. What you say on your phone, your computer knows, and the other way round. Sioul says only that your own filter judged it, never why. Nothing is deleted.

A message the filter moved stays here while it is in the Junk folder and you have said nothing of it; one it flagged, for two weeks, even after you close the Porch with **Done for now**.

## Forged mail {#forged-mail}

A message is **forged** when it is not from who it claims to be. Some say so through their own domain, which says it did not send them. Most do not: they come from a real, signed address somewhere else, and only their name, their subject or a domain written in their name claims to be your bank, a public service, a shop, your mail host or yourself. Sioul reads the name, its words written together too ("ServiceExemple"), a domain written in it, and the tag at the start of the subject ("[Exemple] Your domain expires"); a name mentioned further in a subject claims nothing. Someone you know keeps the name they use.

Forged mail waits in its own lane, **Forged**, folded below Spam: never told, never counted, nothing deleted. Its shield never says verified, even when its own domain signed it, since a forger signs with its own domain; in Mail it is under **Forged**, never under **All**. Opened, it shows a banner before its text, "This message is not from Exemple.", with where the claim was read, where it really comes from, and the addresses that name really uses, and **Block**: only when its sender's own domain proved the message, so that you never block the real owner of an address someone forged. Its links say where they really go when you first press them, and open only on a second press.

Its card's control says **Usurped** ([Mail, Legitimate, usurped or spam](mail.md#legitimate-usurped-or-spam)):

- **Legitimate**: it goes back to its lane, or to your inbox, on all your devices. When its sender's own domain proved the message, that domain passes for that name from then on; **Undo** takes it back, and so does **Usurped** chosen later on a message from that domain.
- **Usurped**: into the address's folder for usurped mail, with **Undo**.
- **Spam**: into the junk folder instead, and your filter learns it as spam.

**Its own folder.** Usurped mail can go into a folder of its own on each address, apart from Junk. The first time you choose **Usurped** on one of its messages, the card asks where usurped mail of that address goes: one of your folders, or a new one under the name you type, offered as "Forged". Sioul never makes it on its own. Once it is chosen, the card shows it and the message goes there. Choosing it moves nothing else by itself. Moving forged mail there as it arrives is a switch of its own on the address's card, off until you turn it on. It moves only while all your devices share the part **Spam filter**, which carries what you said on each, and only once a device has read what you said on the others: a message you said is genuine on your phone never moves on your computer. In the window each move is said with **Undo**; what moved, there or in your phone's background, stays in this lane for two weeks and in your mail under **Forged**, with the word "forged". Mail whose domain's check alone failed, mailing lists and replies to your own messages never move by themselves, nor does anything already in Junk.

**The brands Sioul knows.** Besides your mail host and your own addresses, Sioul knows the brands and public services of every country, each with the domains it really sends from, a domain of its own such as ".leclerc" included. A brand of another country than yours only marks a message. So does a longer name a brand goes by that holds its own, such as "Apple Inc.". A name that is also an everyday word ("Orange", "Free", "Action", "Visa") counts only alone or beside the words of a service, so "Orange County Library" is someone's own. A name that is also a first name ("Alan", "Lydia") never counts alone: someone who signs "Lydia" is a person. Only a brand of your countries or of everyone's that Sioul is sure of, from its own lists or from several sources that agree, moves mail into the folder; the others only mark it. A mail provider where anyone can open a mailbox (Gmail, Orange, and about 2,900 others) is never anyone's own domain: a stranger writing from there is never taken for someone you know. In Settings ▸ Words, **Borrowed names**, you can add a brand, give one another domain, take one away, or say which ones only mark a message.

**Your spam filter never learns from it.** Mail in that folder is left out of your own filter's training, whatever folder it came from: a fake copies the words of the real mail it imitates, and would teach them as spam.

## Reading a message {#reading-a-message}

A message opens on the right. Before its text:

- **who sent it**, and how far its origin is proven: the shield after the name ([how a sender is checked](mail.md#how-a-sender-is-checked));
- **to whom**, copied to whom, when, the subject;
- **why it is here**, folded until you ask.

Then the text, made safe:

- HTML mail keeps its paragraphs, lists, bold text, links and pictures, and its tables when they are tables. Nothing else is shown: no styles, no scripts. The pictures it would fetch from the network wait until you ask, and nothing runs ([Mail, Reading](mail.md#reading)).
- Earlier messages that a reply quotes are folded under **Show the earlier messages**. A signature is dimmed.
- Every link shows its full address under the message before it opens: while the pointer is on it, or after a first tap on a touch screen.
- **Attachments** are folded, one line each with their kind, name and size. Opening or saving one runs the antivirus first; if the computer has none, Sioul says so and asks before opening. Android has none Sioul can call: there Sioul says the file is not checked. A program is never started from a mail. See [Mail, Attachments](mail.md#attachments).

From the message: reply, forward, archive, delete, and the rest, as on the [Mail](mail.md) page. A newsletter has **Unsubscribe** too ([Mail](mail.md#unsubscribing)).

## Done for now {#done-for-now}

**Done for now** closes the Porch on what it showed. Anything newer waits for the next time it opens, even mail that reached the server earlier and arrived here later.

Closing the Porch tells nothing to the server: no message is marked read by it. Only opening a message marks it read, as in any mail program. Once you said [what each device is for](hours.md#what-each-device-is-for), a message opened on a device that is not for its address is read there only, as a line above its text says: it stays new on the device that is for it.

An address the Porch was never closed on shows its last two weeks only. Older mail stays in [Mail](mail.md), where it belongs.

## Above the lanes {#above-the-lanes}

When there is something, a few lines come before the lanes:

- **On a device that does not share yet**, a card offers to join your other devices and bring their settings, accounts and hours here, with a button for each way to join (your Nextcloud's sign-in, or the folder a sync app carries) and **Leave as is** (which stops asking). See [Sharing](sharing.md#a-new-device-through-your-nextclouds-sign-in).
- **When your hours are not set**, a card asks for them, with **Set my hours** (which opens Settings at them) and **Leave as is** (which stops asking).
- **When your night is not set**, a card says that nothing keeps notifications away while you sleep, with **Set my night** (which opens Settings ▸ Hours where meals and the night are set) and **Leave as is**. See [Hours](hours.md#sleep).
- **When the move of Sioul's lists did not finish on this device**, a card says that your lists stay where they were, with **Where Sioul keeps its lists** to try again; and when files of your notes folder changed since your lists left it, it names them, until you press **Seen**. See [Sharing](sharing.md#where-sioul-keeps-its-lists).
- **The people Sioul made** from what your agendas and papers already named, shown once, in your hours for your admin: who, and what named each. Nothing to answer: they are in Contacts ▸ Your people ([Contacts](contacts.md#household)).
- **Notes deleted many at once**, on a device that shares its notes: how many went, from which folders, when, and when they leave your other devices by themselves, with **Put them back**, **Take them out now** and **Leave as is**. Nothing has to be pressed. Said once: once shown, the card does not come back after you leave the Porch; Settings says it as long as it lasts. See [Sharing](sharing.md#notes-and-papers).
- **The topics Sioul started** from the senders it knows, the first time enough mail is here: which ones, and where to rename or remove them, with **Leave as is** ([Mail, Topics](mail.md#topics)).
- **Your own spam filter's training on this device**: that it is learning from your mail for the first time, then how long it took; or that a training that ran past 30 minutes was stopped, with **Try again**. Each with **Leave as is** ([Mail, Your own spam filter](mail.md#your-own-spam-filter)).
- **On Android, what the phone has not allowed Sioul yet** and that it needs here (your texts, other apps' notifications, your contacts): each in a line, with **Allow in Android…** and **Not now**, which puts the card away.
- **On Android, the other apps' notifications Sioul holds**: one line, under the first, says which apps and until when ("Notifications held until 13:00: …"), then which came back ([What reaches you](notifications.md#other-apps-on-a-phone)).
- **Where you stopped**: the line you left when something interrupted you, with its task, until you press **Done**. See [Tasks](tasks.md#starting-and-stopping).
- **Today's doses not marked yet**, from their time on, whether a notification reminded you or not: each with its time, its name and **Taken** (more than half an hour late, **Taken…** asks when you took it). Whatever your hours: a dose is not mail. Each stays until you mark it, the day ends or twelve hours have passed; while you sleep with doses kept silent, they wait for your waking. When another device may know more, the doubt is said under the dose: check before taking it. See [Health](health.md#reminders).
- **Doses due while Sioul was closed**, neither marked nor reminded anywhere: **Taken…** (when you took it) or **Not taken**. A dose whose reminder could not be shown while Sioul was open (notifications not working) is asked about the same way, under its own heading. When another device may know more, the doubt is said under the dose. See [Health](health.md#reminders).

<figure markdown="span">
  [![A card at the top of the Porch: "Your hours are not set: work and your admin come at any time.", a ? at its right, and two buttons, "Set my hours" and "Leave as is".](../assets/screens/porch-hours.png){ loading=lazy }](../assets/screens/porch-hours.png "Open the picture at full size")
  <figcaption>Until your hours are set, the Porch asks once.</figcaption>
</figure>

## The sections, and what you can do with each row {#the-sections}

After those cards, the Porch shows what came in sections, each drawn the same way: its heading, larger and in the accent, with space above it so that it stands out from the rows under it; the arrow that folds it before its words; a **?** right after them that says once what it holds; its rows together on one surface. A click anywhere on the heading's line folds it; screen readers hear it as a heading, to go from section to section. Your folding is kept on this device. A section with nothing new is not shown at all. In this order:

1. **Right now**: codes and links, whatever the hour.
2. **Each project**, then your protected public address.
3. **From yourself**.
4. **From people you know**.
5. **From your phone**: the calls Sioul declined, on your phone and on your other devices, each at a time its caller may reach you, with **Text back**, and **Call back** in its menu ([Calls](calls.md#afterwards-on-the-porch)); once Sioul may read the phone's call history, the calls you missed and those of yours that did not reach them too ([Calls](calls.md#calls-missed)); on a computer, the texts and other apps' notifications your phone sends there, with **Reply** where it works ([What reaches you](notifications.md#messages-on-your-computers)).
6. **Agenda**: two events of yours at once, or too close for the time you keep between them, when someone else's change made it, each said once at a time its agenda may reach you: **Move mine** opens your own event, **Keep both** says it no more, and **Open "…"**, in its menu, opens each of the two ([Agenda](agenda.md#two-events-at-once)).
7. **Sites**: what the websites you keep in Sioul notified, a row per site. Opening the site reads its news ([Sites](sites.md)).
8. **Money**: what is due or expected in the next two weeks, money in as well as out, each with its day, whether it is planned, announced or not final yet, and its amount; what was expected and did not pass on its account is said once. **Open in Budgets** ([Budgets](budgets.md)). Work money only in your work hours, and nothing while you sleep. A payment an account would not hold comes first, work's money or not, with what can cover it. An invoice number two of your devices gave at once (two invoices under one number) is said in one calm row too, in your work hours, until you answer it with a credit note. Then your declarations, in your work hours too: each **Declaration of turnover** from the day after its period, when it can be made ("Fourth quarter 2026 · by Mon 1 Feb"), with the turnover to declare and, under it, the contributions estimated, or for a period with nothing received, "declare €0 by …" (none for the periods before your books begin); while a payment in another currency waits for its euros, "at least" and, under it, what to say; and each **DES**, for services to businesses in other EU countries, from the first day of the next month ("October 2026 · by Fri 13 Nov"), with the invoices it covers under it, "at least" while one of them is in another currency. On these two, the button is **Open the declaration**: your books for that period, where **Declared** says you made it. Said on any of your devices, it leaves the Porch on all of them. Each stays until you say it is declared or dismiss it, or until 60 days after its day; nothing calls it late ([The declaration](budgets.md#the-declaration)).
9. **Paper letters**, only while one waits ([below](#paper-letters)). Not while you sleep.
10. **Filed**, folded; **Someone new**; **Less important accounts**, folded; **Spam**, folded; **Forged**, folded; **Hostile, set aside**, folded, for an address you protect.

Each row says who, what and when on one line (two on a small screen), with its main action: **Open**, **Reply**, **Text back**, **See the scan**, **Open in Budgets**. Beside it, two quiet buttons:

- **Mark read**: the row goes, and what it is about is read too. A message is marked read here and on its server, as reading it would; a text is marked read on the Texts page. Calls and letters have no read state: only Dismiss.
- **Dismiss**: the row goes from the Porch, and nothing else changes: the message stays unread in your mailbox, the letter waits.

Both act at once on all your devices, with ten seconds to change your mind: **Undo**, at the foot of the list. On a small screen, both are in the row's menu, in words, behind the **⋮** every row shows (a long press opens it too); its main action, such as **Open** or **Copy**, stays on the row in words. On a computer, each button keeps its own column, so that Dismiss stands at the same place on every row, and the menu (**⋮**, a right click) holds the rest of what can be done, and something new made from it, such as a task. A message read elsewhere, on your phone or in another mail program, leaves the Porch by itself; so does its notification, where Sioul showed one.

## When Sioul starts {#when-sioul-starts}

Sioul opens on the page you last had on this device, with its tab and where you had scrolled; the Porch on a first start. It shows the Porch and your tasks as you last saw them, at once, while it reads what changed since. They update in place within seconds, without the list moving under your finger. You can use them at once: a message opens from where it is now, and what you mark read or dismiss leaves at once and is recorded as soon as the Porch is up to date; if that message was moved or dealt with on another device meanwhile, one line says so and nothing is done. Codes are never shown from that last view. It is kept on this device only, encrypted like everything Sioul keeps, and never shared.

## Paper letters {#paper-letters}

Paper letters have their own page, **Letters**, where their folder and the two programs that read them are set up ([Papers and letters](papers.md#paper-letters)). Within a minute or two of its scan, each letter waiting is also a row of **Paper letters** here, what it asks under it: the row opens it on the Letters page, **See the scan** opens the scan, and its menu makes a task for its date, puts its appointment in the agenda, or files it when you are done.

A letter leaves the Porch once it is dealt with: when you file it, when you dismiss its row, or when the task made for it is done, by a rule that comes with Sioul and that you can turn off on the Rules page ([Papers, letters and sites](rules.md#papers-letters-sites)). It stays on the Letters page, among the letters filed, and the rule's **Undo** sets it waiting again. A date asked that has gone by takes nothing away. Letters you write, drafts or sent, are your own and never come to the Porch.

Sioul on Android reads no scans: it shows the letters your computer read.

## With an AI agent {#with-an-ai-agent}

An agent you connect ([Using an AI agent](ai-agent.md)) reads the Porch lane by lane while **Mail and drafts** is on **Read only** in **Settings ▸ AI agents**: who each message is from, and whether it is genuine or forged. A code that came is said, and masked unless you open codes. Outside your admin hours it is told when the Porch opens, and reads it only if you ask it to.

On **Read and change**, and when you ask, it says a message is legitimate, usurped or spam, or gives it a topic. Sioul's window does it, with **Undo**.

## Why it works this way {#why-it-works-this-way}

- Checking mail three times a day lowered daily stress in a randomised trial (Kushlev & Dunn 2015). Batching notifications helped attention and mood, while having none at all made people more anxious (Fitz et al. 2019): what helps is predictability, not silence. So the Porch opens in hours you choose, and says when.
- Interrupted people work faster, with more stress and frustration (Mark, Gudith & Klocke 2008), and a notification left unanswered still costs attention (Stothart, Mitchum & Yehnert 2015). So nothing pops up outside the times you choose, one notification says a whole batch, and nothing moves under your eyes when mail arrives.
- People avoid information they expect to hurt (Sweeny et al. 2010). So what a message is, who sent it and how far that is verified come before its text.
- A signature proves the domain a message comes from, never the name it shows: the large mail services check the two apart (Microsoft 365's anti-phishing policies, 2026), and a warning on a forged message helps without being enough on its own (Hu & Wang 2018). So forged mail is set apart and says why. Spam that carries the words of real mail teaches a learned filter to call real mail spam (Nelson et al. 2008). So forged mail goes to a folder of its own, and your spam filter never learns from it.
- Phishing borrows many brands, most of them seldom: 941 brands were targeted in one quarter of 2026, half of them five times or fewer (APWG, 2026). A short list misses most of them, and matching every name a company goes by would catch ordinary words. So Sioul ships the brands of every country, each with the domains it sends from, gathered before each release from open sources: Wikidata, Phishpedia's list of phished brands, the Zenodo phishing website dataset (I K A A Putra, 2023, CC BY 4.0), the French State's list of public-sector domains (DINUM, Licence Ouverte 2.0), the MISP warning lists, and public DNS records. It matches the names a brand signs with, and its longer names that hold one of them ("Apple Inc."), never every alias (a description or a common phrase would catch ordinary mail), and a domain one source alone gives never counts.
- 78 % of autistic adults avoid the phone where they can (Doherty et al. 2022), and people anxious about admin find it the hardest channel (Holkar, Evans & Langston 2018). So a call Sioul declined waits here, at a time its caller may reach you, with **Text back** first.
- People look at their accounts less when it goes badly (Olafsson & Pagel 2017), and alerts that came unasked cut overdraft charges by a quarter, where an invitation to sign up lowered nothing (Caflisch et al. 2018; FCA 2018). So a payment an account would not hold comes unasked, first in Money, with what can cover it.
- URSSAF asks a declaration each month or each quarter, by a day it moves after a weekend, even when nothing was received (autoentrepreneur.urssaf.fr), and a declaration of services to EU businesses is due by the 10th working day of the month after each month that had them (douane.gouv.fr). So each comes to Money from the day it can be made, a zero one too, with its day, quietly, and stays until you say it is declared or dismiss it: a day to declare by is a day, never a red mark.
- Partners argued over clashes neither had looked for (Thayer et al. 2012), and family plans broke at the changes from routine (Davidoff, Zimmerman & Dey 2010). So a clash that someone else's change made is said here once, never as a count or a colour.

More in [what the research says](../dev/research.md), findings 1, 2, 4, 34, 39, 47 and 81.

## Going further {#going-further}

### Real time {#real-time}

**Fetch mail every minute**, a line to tick in the menu of **Refresh everything**, at the foot of the places, fetches every folder of every address each minute, for a code or a password you are waiting for, and does nothing else: the Porch keeps its hours. The status line says until when ("Mail fetched every minute until 15:55."). It switches itself off when the hours you ticked it in end, never later than the night's start (midnight if no night is set), and after an hour when ticked at night; untick it sooner to go back to the usual pace. **Let everything through**, in the card **Now**, fetches every minute too ([What reaches you](notifications.md#the-button-and-its-card)).

**Show all mail here, now**, a small button at the Porch's top, beside its ⚙, shows every lane and every address at any hour, on this device alone, until **Done for now**; it tells nothing. To be reached by everyone for a while, on every device, see [Let everything through](notifications.md#let-everything-through).

### A public address, protected {#a-public-address-protected}

An address you publish brings work, and sometimes insults. On its card in [Accounts](accounts.md#a-mail-address), **Protected against harassment** has its mail read on your device before you see it:

- **its tone**: calm, rude, or hostile (insults aimed at you, harassment, threats), from word lists in French and English;
- **its topic**: work, a question, the press, thanks, a donation, something else.

Hostile mail goes to its own folded lane, which shows neither the sender's name nor the subject. Opening one asks first: it can wait, go to someone you trust (**Forward to someone you trust**), or go away (blocked, deleted). Reading it anyway is your choice, at a time that suits you. The rest of the address's mail has its own lane, work first; where its row has room, each message says its topic, and "rude" when it is.

**Let the AI read it first**, below it, is off unless you turn it on. Then the messages in that address's inbox are sent to Anthropic's Claude, whoever sent them, those already there when you turn it on included, so that it says their tone and topic more finely than word lists can. What leaves your device is each message's subject and the first 4,000 characters of its text, masked as an AI agent gets them: codes, sign-in links, account and card numbers are hidden, since the shield needs a message's tone, not its numbers. The key for Anthropic's service is typed once in Accounts and kept in your keyring. A work or school Microsoft address has no such switch: its mail is its organisation's too, and Microsoft's terms ask the organisation's consent before it goes to another company; its card says so, and its word lists still protect it.

### The Porch's settings {#the-porchs-settings}

The ⚙ at the top of the Porch holds what is the Porch's alone:

- **Projects shown here**: which projects have a section on the Porch, one per line. The others' mail stays on their page in Projects.
- **Calls ▸ Calls your phones declined**: on unless you turn it off, the calls your phones declined wait on this device's Porch too; off, each phone lists only its own, and your computers none ([Calls](calls.md#on-your-computers)).
- **Calls ▸ A call that reached their voicemail**: 90 seconds unless you choose 60 or 120 ([Calls](calls.md#calls-missed)).
- **How mail is sorted**: every lane, in the order mail is sorted, with its rules; under From people you know, **Senders you know**, the list of those you let in, its one place (each lane's help, its **?**, says how mail lands there, and no longer edits it).

What belongs to something else is set where that thing is: an address's rank and protection on its card in [Accounts](accounts.md), a project's routes on its page in [Projects](projects.md), who may write to you when in Settings ▸ [What reaches you](notifications.md#by-person), your hours in [Settings](settings.md#hours), the words that make a sender automatic (no-reply…) in [Settings ▸ Words](settings.md#words), how a message reads in [Settings ▸ Display](settings.md#display).

#### Some addresses first, others last {#some-addresses-first-others-last}

On each address's card in Accounts, **Priority**: *More important*, *Normal* or *Less important*. Mail of the more important addresses comes first in every lane, with the words "More important" where its row has room, and a folded lane that holds some opens by itself. Mail of the less important ones skips the screener and waits folded at the bottom. Their codes still come at once.

## Compared with other apps {#compared-with-other-apps}

As of October 2026, from each app's own documentation; the second table, as of November.

✓ documented; **partly**, with a note; ✗ not found in the app's own documentation (for Sioul: not built); ? not confirmed; — not applicable. Sioul's column was checked against its code.

HEY holds the closest idea on who may enter, its Screener and Imbox; Gmail, Outlook and Apple Mail sort mail into categories or tabs; Superhuman splits the inbox. Proton Mail, Thunderbird and FairEmail are compared on [the Mail page](mail.md#compared-with-other-apps): none of them holds a stranger's first message or shows mail by hours.

| | Sioul | HEY | Gmail | Outlook | Apple Mail | Superhuman |
|---|---|---|---|---|---|---|
| Sorts new mail into lanes by itself | ✓¹ | partly² | ✓³ | partly⁴ | ✓⁵ | ✓⁶ |
| Sections of your own in the inbox (a project, a client) | ✓⁷ | ✗⁸ | ✓⁹ | ✗¹⁰ | ✗¹¹ | ✓¹² |
| A stranger's first message waits until you let them in | ✓ | ✓¹³ | ✗ | partly¹⁴ | ✗¹⁵ | ✗ |
| New mail shown only in the hours you choose | ✓¹⁶ | ✗ | ✗ | partly¹⁷ | partly¹⁸ | ✗ |
| Notifications by who wrote, and when they may reach you | ✓¹⁹ | partly²⁰ | partly²¹ | partly²² | partly²³ | partly²⁴ |
| The code you just asked a site for, at once | ✓²⁵ | ✗ | ?²⁶ | ✗ | ✓²⁷ | ✗ |
| No unread counts or badges | ✓²⁸ | ✓²⁹ | ?³⁰ | ✗³¹ | ✗³² | ✗³³ |
| Forged mail and borrowed names set aside first, with the reason | ✓ | partly³⁴ | partly³⁵ | partly³⁶ | partly³⁷ | —³⁸ |
| Deletes nothing by itself | ✓³⁹ | ✗⁴⁰ | ✗⁴¹ | ✗⁴¹ | ✗⁴¹ | —³⁸ |
| Hostile mail to a public address held back, its words hidden | ✓ | ✗⁴² | ✗⁴² | ✗⁴² | ✗⁴² | ✗⁴² |
| Works with the addresses you already have | partly⁴³ | ✗⁴⁴ | partly⁴⁵ | ✓ | ✓ | partly⁴⁶ |

1. Sioul: people you know, someone new, a project, newsletters and notifications, what is set aside.
2. HEY: you choose, for each sender you let in, the Imbox, The Feed or the Paper Trail; "HEY won't move anything anywhere until you tell it to."
3. Gmail: five fixed categories (Primary, Social, Promotions, Updates, Forums).
4. Outlook: two tabs, Focused and Other.
5. Apple Mail: four fixed categories (Primary, Transactions, Updates, Promotions), since iOS 18.2 and macOS 15.4, not in every country.
6. Superhuman: Important and Other, and ready-made splits (VIP, Team, News, Calendar).
7. Sioul: a lane per project, by its senders, domains or words.
8. HEY: three fixed places; labels, bundles and workflows instead.
9. Gmail: Multiple Inboxes, on a computer, made from searches or labels.
10. Outlook: two tabs; folders and rules instead.
11. Apple Mail: fixed categories; on a Mac, Smart Mailboxes are saved searches beside the inbox.
12. Superhuman: splits of your own by sender, recipient, subject or label.
13. HEY: the Screener; your decision is private and can cover a whole domain.
14. Outlook: Sender Screening, for personal Microsoft accounts, off until you turn it on; new senders' mail waits at the top of the inbox until you allow or block them.
15. Apple Mail has none; the Messages app screens unknown senders.
16. Sioul: outside your hours, the Porch shows only the codes you asked for, what you send yourself, and the mail of the circles you let through then (your safe senders and your Always through people, unless you change it).
17. Outlook: on a phone, notifications can be muted on a schedule; the mail itself still shows.
18. Apple: a Focus, which is a system setting, can show only some accounts at chosen times.
19. Sioul: one quiet notification per batch, at the times each sender's circle allows.
20. HEY: notifications off by default, on for the people or threads you choose; no schedule in its documentation.
21. Gmail: all mail, high priority only, or none; per label on Android.
22. Outlook: on a phone, all mail, Focused only, or none, and quiet times.
23. Apple Mail: VIPs and chosen mailboxes; times through the system's Focus.
24. Superhuman: high priority only, or chosen splits on a phone; no schedule in its documentation.
25. Sioul: a notification with the code, on a computer (with **Copy the code** on Linux) and on Android (with **Copy the code** and **Open the message**); its row on top of the Porch, and on Android the home-screen card.
26. Gmail: not in Google's documentation; only the press reports a "Copy code" card in its apps.
27. Apple: codes received in Mail fill in by themselves in Safari, since iOS 17 and macOS Sonoma.
28. Sioul shows none; on Android, its notifications are made without the launcher's dot on Sioul's icon.
29. HEY: no counts, and no badges by design.
30. Gmail: not confirmed in Google's documentation.
31. Outlook: the app's badge counts unread mail, all or Focused only; iOS can turn it off.
32. Apple Mail: badges per account, which you can turn off; on an iPhone the count is the Primary category's.
33. Superhuman: each split shows its number of conversations; the desktop badge counts the current split.
34. HEY: a warning on mail from a sender you let in when it fails its domain's checks.
35. Gmail: a question mark on unauthenticated mail; spam says why, a lookalike of a known sender's address among the reasons.
36. Outlook: a "?" and "via"; impersonation checks only in Defender for Office 365, for businesses.
37. Apple: iCloud Mail applies the sender domain's DMARC policy on its servers; Apple's guides show no reason given in Mail.
38. Superhuman reads Gmail or Microsoft 365 mailboxes: their checks and their deletions apply.
39. Sioul deletes nothing; your provider may empty its own Junk folder (Gmail after 30 days).
40. HEY: spam and screened-out mail deleted after 90 days.
41. Spam deleted after 30 days (Outlook.com: between 10 and 30 days; Apple: in iCloud Mail).
42. They let you block or screen out a sender once you have read them; none holds mail back by its tone.
43. Sioul: any IMAP and SMTP server; Gmail with a Google key of your own or an app password; Outlook.com, Hotmail and Microsoft 365 signed in on Microsoft's page, not yet tried with a real Microsoft account.
44. HEY: HEY addresses only; other mail can be forwarded in.
45. Gmail: other accounts in its phone apps; on the web, until January 2027.
46. Superhuman: Gmail and Microsoft 365 accounts only.

**Gathering mail, and when it comes**

On when mail comes, SaneBox and Shortwave come closer than any tool in the first table, and go further than Sioul on some points. SaneBox's Digest sums up what waited on the days and times you choose, where Sioul's one notification says how many e-mails wait and names the first senders. Shortwave's delivery schedules hold any label's, sender's or list's mail until the times you set for it. No page read describes the whole view of your mail following your hours and each sender's circle together, which is what the Porch does.

| | Sioul | HEY | Gmail | Superhuman | SaneBox | Spark | Shortwave |
|---|---|---|---|---|---|---|---|
| Less urgent mail gathered apart from the rest | ✓¹ | ✓² | ✓³ | ✓⁴ | ✓⁵ | ✓⁶ | ✓⁷ |
| Mail held back until times you choose | ✓⁸ | ✗ | ✗ | ✗ | partly⁹ | ✗ | ✓¹⁰ |
| What waited summed up at times you choose | partly¹¹ | ✗ | partly¹² | ?¹³ | ✓¹⁴ | ✗ | ?¹⁵ |
| Notifications by who wrote, and when they may reach you | ✓¹⁶ | partly¹⁷ | partly¹⁸ | partly¹⁹ | ?²⁰ | partly²¹ | partly²² |

1. Sioul: lanes on the Porch; newsletters and notifications folded ([The lanes](#the-lanes)).
2. HEY: for each sender, the Imbox, The Feed or the Paper Trail. The Feed holds newsletters, the Paper Trail receipts and confirmations.
3. Gmail: five fixed categories.
4. Superhuman: a split of your own for newsletters.
5. SaneBox: moves less important mail into a folder, @SaneLater, on your own mail server.
6. Spark: sorts into personal mail, newsletters and notifications, with people at the top.
7. Shortwave: bundles, one line in the inbox per label, sender or mailing list.
8. Sioul: outside your hours, the Porch shows only the mail of the circles you let through then, and nothing of the rest until your hours ([When it opens](#when-it-opens)); the Mail page still lists it, by what each address is for.
9. SaneBox: less important mail goes to a folder you can open at any time; only the Digest comes at set times.
10. Shortwave: delivery schedules for any label, sender, mailing list or channel, at times you choose. Held mail stays on its Snoozed page and in search.
11. Sioul: one notification when the time comes ("The Porch opens: three e-mails wait for you."), with the first senders and subjects, then the Porch itself ([New mail, told at its times](#new-mail-told-at-its-times)).
12. Gmail: AI Inbox gives suggested to-dos and topics to catch up on, in beta, in the US and in English, on paid plans, from the Primary tab. You open it and refresh it; no schedule in its documentation.
13. Superhuman: nothing of the kind in the pages read; its help centre refused the read that day.
14. SaneBox: the Digest, a summary of its folders, on the days and times you choose.
15. Shortwave: its pricing page names AI summaries of the inbox; whether they come on a schedule is not confirmed.
16. Sioul: one quiet notification per batch, at the times each sender's circle allows.
17. HEY: notifications off by default, on for the people or threads you choose; no schedule in its documentation.
18. Gmail: all mail, high priority only, or none; per label on Android. With categories on, new-mail notifications cover Primary only.
19. Superhuman: high priority only, or chosen splits on a phone; no schedule in its documentation.
20. SaneBox "doesn't send or receive emails"; the pages read do not speak of phone notifications.
21. Spark: only priority senders notify; strangers and automated mail are muted. No schedule on that page.
22. Shortwave: push notifications set by label or sender; whether a delivery schedule also holds them is not stated.

??? info "Sources"
    Superhuman's help centre was read through its own public interface, since its pages refused automated reading that day.

    - HEY, features (the Screener, the Imbox, The Feed, Paper Trail, notifications, workflows): <https://www.hey.com/features/>, read 8 October 2026.
    - HEY, the HEY way (no numbers): <https://www.hey.com/the-hey-way/>, read 8 October 2026.
    - HEY, notifications (no badges): <https://help.hey.com/article/772-notifications>, read 8 October 2026.
    - HEY, spoofed senders: <https://help.hey.com/article/741-how-did-a-spammer-spoof-my-email-address>, read 8 October 2026.
    - HEY, emptying the trash, spam and screened-out mail (90 days): <https://help.hey.com/article/1014-empty-trash-spam-or-screened-out>, read 8 October 2026.
    - HEY, labels: <https://help.hey.com/article/884-labels>, read 8 October 2026.
    - HEY, frequently asked questions (no IMAP, forwarding in): <https://www.hey.com/faqs/>, read 8 October 2026.
    - HEY, apps: <https://www.hey.com/apps/>, read 8 October 2026.
    - Gmail, categories: <https://support.google.com/mail/answer/3094499>, read 8 October 2026.
    - Gmail, inbox types and Multiple Inboxes: <https://support.google.com/mail/answer/186531>, read 8 October 2026.
    - Gmail, notifications: <https://support.google.com/mail/answer/1075549>, read 8 October 2026.
    - Gmail, authentication: <https://support.google.com/mail/answer/180707>, read 8 October 2026.
    - Gmail, spam and the reasons shown: <https://support.google.com/mail/answer/1366858>, read 8 October 2026.
    - Gmail, spam and trash deleted after 30 days: <https://support.google.com/mail/answer/7015314>, read 8 October 2026.
    - Gmail, other accounts: <https://support.google.com/mail/answer/16604719> and <https://support.google.com/mail/answer/17101213>, read 8 October 2026.
    - Outlook, Focused Inbox: <https://support.microsoft.com/en-us/outlook/mail/focused-inbox-for-outlook>, read 8 October 2026.
    - Outlook, Sender Screening: <https://support.microsoft.com/en-us/outlook/sender-screening>, read 8 October 2026.
    - Outlook, notifications and quiet time: <https://support.microsoft.com/en-us/outlook/how-can-i-turn-push-notifications-and-sounds-on-or-off>, read 8 October 2026.
    - Outlook, the badge count: <https://support.microsoft.com/en-us/outlook/what-does-the-badge-count-icon-represent-and-how-do-i-change-it>, read 8 October 2026.
    - Outlook, phishing and suspicious behaviour: <https://support.microsoft.com/en-us/outlook/mail/phishing-and-suspicious-behavior-in-outlook>, read 8 October 2026.
    - Outlook, anti-phishing policies in Defender for Office 365: <https://learn.microsoft.com/en-us/defender-office-365/anti-phishing-policies-about>, read 8 October 2026.
    - Outlook, junk filter (30 days): <https://support.microsoft.com/en-us/outlook/filter-junk-email-and-spam-in-outlook>, read 8 October 2026.
    - Outlook, mail sent to junk by mistake (10 to 30 days): <https://support.microsoft.com/en-us/office/mail-goes-to-the-junk-folder-by-mistake-f409b58c-2617-47e2-8a97-cab612d98eff>, read 8 October 2026.
    - Apple Mail, categories: <https://support.apple.com/guide/iphone/use-categories-iphfe4a36baf/ios>, read 8 October 2026.
    - Apple, versions with categories: <https://support.apple.com/en-us/121161> and <https://support.apple.com/en-us/120283>, read 8 October 2026.
    - Apple Mail, rules and Smart Mailboxes on a Mac: <https://support.apple.com/guide/mail/automatically-sort-incoming-emails-mlhlp1190/mac>, read 8 October 2026.
    - Apple Mail, Focus filters: <https://support.apple.com/guide/iphone/filter-emails-iph057d5e515/ios>, read 8 October 2026.
    - Apple Mail, notifications and VIPs: <https://support.apple.com/guide/iphone/set-email-notifications-iphc13a970c8/ios>, read 8 October 2026.
    - Apple Mail, checking your mail (the badge count): <https://support.apple.com/guide/iphone/check-your-email-iph461684497/ios>, read 8 October 2026.
    - Apple, codes from Mail: <https://support.apple.com/en-us/118723>, read 8 October 2026.
    - Apple, macOS Sonoma announcement (codes from Mail in Safari): <https://www.apple.com/newsroom/2023/06/macos-sonoma-brings-new-capabilities-for-elevating-productivity-and-creativity/>, read 8 October 2026.
    - Apple, screening unknown senders in Messages: <https://support.apple.com/guide/iphone/screen-and-filter-texts-iph203ab0be4/ios>, read 8 October 2026.
    - Apple, iCloud Mail's checks: <https://support.apple.com/en-us/102322>, read 8 October 2026.
    - Apple, junk mail in iCloud (30 days): <https://support.apple.com/guide/icloud/manage-junk-mail-mm6b1a2ced/icloud>, read 8 October 2026.
    - Superhuman, default Split Inbox: <https://help.superhuman.com/hc/en-us/articles/46005619081101-Default-Split-Inbox>, read 8 October 2026.
    - Superhuman, custom Split Inbox: <https://help.superhuman.com/hc/en-us/articles/46005636204941-Custom-Split-Inbox>, read 8 October 2026.
    - Superhuman, email notifications (and badges): <https://help.superhuman.com/hc/en-us/articles/46005802618765-Email-Notifications>, read 8 October 2026.
    - Superhuman, managing accounts: <https://help.superhuman.com/hc/en-us/articles/46005777934733-Managing-Accounts>, read 8 October 2026.
    - Superhuman, keeping your emails out of spam (filtering is the provider's): <https://help.superhuman.com/hc/en-us/articles/46005520093453-Keeping-Your-Emails-Out-of-Spam>, read 8 October 2026.
    - Superhuman, download (platforms): <https://help.superhuman.com/hc/en-us/articles/46005778798605-Download-Superhuman-Mail>, read 8 October 2026.
    - HEY, The Feed: <https://www.hey.com/features/the-feed/>, read 6 November 2026.
    - HEY, the Paper Trail: <https://www.hey.com/features/paper-trail/>, read 6 November 2026.
    - Gmail, categories: <https://support.google.com/mail/answer/3094499?hl=en>, read 6 November 2026.
    - Gmail, AI Inbox: <https://support.google.com/mail/answer/16845247>, read 6 November 2026.
    - Superhuman, splitting your inbox (2021): <https://blog.superhuman.com/how-to-split-your-inbox-in-superhuman/>, read 6 November 2026.
    - Superhuman, stopping unnecessary email (2025): <https://blog.superhuman.com/how-to-stop-unnecessary-email/>, read 6 November 2026.
    - SaneBox, how it works: <https://www.sanebox.com/help/155-how-does-sanebox-work>, read 6 November 2026.
    - SaneBox, the Digest: <https://www.sanebox.com/help/170-daily-digest-how-to-guide>, read 6 November 2026.
    - SaneBox, when the Digest comes: <https://www.sanebox.com/help/176-daily-digest-do-you-fear-missing-important-emails>, read 6 November 2026.
    - Spark, its Smart Inbox: <https://sparkmailapp.com/features/smart_inbox>, read 6 November 2026.
    - Spark, its smart notifications: <https://sparkmailapp.com/features/smart_notifications>, read 6 November 2026.
    - Shortwave, its settings and delivery schedules: <https://www.shortwave.com/docs/guides/customize-your-shortwave-settings/>, read 6 November 2026.
    - Shortwave, batched delivery (2022, updated 2023): <https://www.shortwave.com/blog/batched-delivery/>, read 6 November 2026.
    - Shortwave, bundles: <https://www.shortwave.com/docs/guides/bundles/>, read 6 November 2026.
    - Shortwave, pricing: <https://www.shortwave.com/pricing/>, read 6 November 2026.

## For technical readers {#for-technical-readers}

### The order of the lanes {#the-order-of-the-lanes}

The lanes are decided in this order, what protects you most first: set aside (forged, a borrowed name, your provider's spam on a stranger's mail); hostile, for a protected address; your own filter's catches; codes and links; a project; mail from yourself, when it is verified; a protected address's own lane; less important addresses; newsletters and automatic senders (`List-Id`, `List-Unsubscribe`, `Precedence: bulk`, addresses such as no-reply); the screener; people you know. A message in a conversation that a project holds goes to that project too, from someone of that conversation only, unless it was set aside, is a code, or is hostile. Blocked senders are left out before any of this.

### Before any list is read {#before-any-list-is-read}

Each message is checked first ([how a sender is checked](mail.md#how-a-sender-is-checked)). Forged mail is set aside whatever your lists say, even when it names someone you marked safe. A borrowed name is looked for only in mail from someone Sioul does not know: a person in your address books, let in, safe, or on a list by their own address keeps the name they use, and is never taken for impersonation. Mail nothing authenticates (SPF and DKIM both failed, with no DMARC pass and no ARC seal from your provider or one of your domains) is read as a stranger's: no People lane, a stranger's times, no protection from spam, no project lane by its address, and a borrowed name in it is found whatever address it shows. Spam verdicts apply to strangers only, whether your provider's (SpamAssassin's or rspamd's headers, read only where your provider wrote them) or your own filter's: never to your address books, your lists, those you let in, a code, a project's mail, your own verified mail, or a message you said is not spam, on any device or in another mail program (`$NotJunk`).

### Codes {#codes}

Each inbox stays open with IMAP IDLE (RFC 2177), renewed every five minutes, so a code reaches you within seconds of reaching your provider. The detector reads French and English: codes of 4 to 8 digits, grouped or prefixed (`123-456`, `G-482913`), letters and digits beside their words; temporary passwords, resets, sign-in links and addresses to confirm. Dates, prices, phone numbers, postcodes and shops' codes are left out. With a newsletter's headers, only the subject and the first 1,000 characters are read, where a site puts what you asked for. A code lasts as long as its message says, a week at most; otherwise 30 minutes, a sign-in link an hour, a reset two hours, an address to confirm a day, a temporary password a week. A code that fails DMARC under its domain's policy is forged, list headers or not.

### What the Porch keeps, and where {#what-the-porch-keeps-and-where}

Fetching uses `EXAMINE` and `BODY.PEEK`, so nothing is marked read. **Done for now** is kept on your device, as the newest message shown for each address (its UIDVALIDITY and UID), and reaches your other devices sealed when you share between them; the server is never told.

Each row is a *notice*, named by its source alone, the same on every device (a message by its address and Message-ID). What you say of it (**Dismiss**, **Mark read**) is a line in your device's own log, which reaches your other devices sealed; the newest word wins. A word is forgotten a week after it was said, once what it is about has left the Porch. A Sioul too old to know this log still reads the calls' and the phone's messages' words, which are written where it looks for them.

### Notifications {#notifications}

Each device keeps a ledger of what it told, hashed (no address, no Message-ID), for 30 days, so that nothing is told twice. With a phone and a computer, only the device you used last tells; once you said [what each device is for](hours.md#what-each-device-is-for), what is not for it waits for a device it is for. On a phone, only a batch with someone Always through in it passes the do-not-disturb Sioul turned on, with a sound; on a computer no new-mail notification does: the Porch keeps the mail.

### The AI reading of a protected address {#the-ai-reading-of-a-protected-address}

Off unless you turn it on for one address. Then each message in that address's inbox that the AI has not read yet, whoever sent it, is sent to Anthropic's API (Claude Haiku 4.5), the newest first, twenty at a time: its subject and the first 4,000 characters of its text, with the masks an AI agent gets (codes, sign-in links, IBANs, card and social security numbers hidden; a message that gives a password withheld whole). Claude answers with a tone, a topic and one neutral line; the answer is kept on your device under the message's Message-ID and a digest of who sent it and what it says, so that the message is not sent again, and a message borrowing another's Message-ID is read anew. An answer not in the form asked is not kept: the word lists judge that message, and it is sent once more at most, at the next round; after a second such answer, never again, so that its subject and text do not go to Anthropic round after round. The key for Anthropic's service stays in your keyring, and no redirect is followed, so that the key goes to Anthropic alone.
