---
description: Sioul for consultants and freelancers - a project per client, its mail routed to it, its time counted as you work, the invoice made from that time and numbered without gaps, GitHub's issues as tasks for those who write code, and a day lived with it. One window, your own files, no subscription.
---

# Sioul for consultants and freelancers {#working-for-clients}

"I sell my time, and the admin of selling it eats the time I sell."

Freelancers, consultants, the self-employed: you sell your time. Usually that takes a time tracker, a spreadsheet of hours, an invoicing service, and your mail open beside them, with your memory holding it all together.

In Sioul it is one loop, in one window. The client's mail comes to their project. The work is counted while you do it. The invoice is made from what was counted, and waits in your budget until it is paid.

<figure markdown="span">
  [![The Projects page: Search and Filters above three projects on the left, each with its ⋮: Fernhill Library — website, chosen ("Fernhill Library · 5 tasks open · …"), Income tax 2026 ("Waiting · 3 tasks open") and Winter concert ("one task open"). The first is open on the right, with Edit and ⋮: under its title, "For a client · Fernhill Library · €55.00 an hour"; Where things stand, its Next step "Sketch two layouts for the homepage", Waiting for "Invoice Fernhill for the mock-up stage · Waits for “Send the mock-up to Iris”.", Next date "Invoice Fernhill for the mock-up stage · Date asked", with its day; "Its other notes and files (2)", folded; Board, List, Gantt, Note time and Make the invoice; "5 tasks open, 2 done", then the time noted and the time to bill, with its amount; the link Kept from AI agents; "Client profile: A business · France · 904 123 452 · accounts@fernhill.example.com", with Client profile…; "Mail that comes here by itself", folded; Invoices, No. 2026-001 with its day and €990, Paid ticked, with Print again; On one line of time, Coming: "Invoice Fernhill for the mock-up stage" and its day; at the foot, Add, Link to…, Ties with 24, and Delete greyed.](../assets/screens/projects.png){ loading=lazy }](../assets/screens/projects.png "Open the picture at full size")
  <figcaption>A client's project: its tasks, its time, its mail, its invoices, on one line of time.</figcaption>
</figure>

## The loop, from the first mail to the paid invoice {#the-loop-from-the-first-mail-to-the-paid-invoice}

1. **A project per client.** **New ▾ ▸ A project**, then **For a client: its time is billed at an hourly rate**: who it is for, what an hour costs, and the budget where its money is expected. When **For** names one of your contacts (their name, or their organisation), the invoice takes the client's profile when they have one ([Your clients](time.md#your-clients)), else the contact's postal address. **Link to…**, on the project's page, ties the client's contact to it, with whatever else belongs there: a note, an event, a site. [Projects](projects.md#making-a-project)
2. **Their mail comes by itself.** Give the project the client's domain or addresses, words of a subject, or of an attachment's name ("quote"): the messages that match are filed with it as they arrive, each with the reason it came. Replies follow their conversation. Sioul checks who sent each message first: forged mail is never filed with a client's project, even when its address looks like theirs. [Mail that comes here by itself](projects.md#mail-that-comes-here-by-itself)
3. **The work fits in your working hours.** The project's tasks, as a board, a list or a Gantt chart; the one next step, placed in the hours you keep for work. [Tasks](tasks.md)
4. **Time counts while you work.** The minutes of a focus session go to its task, and to the task's project. A meeting, a call, work done away from the timer: **Note time**, from when to when. A task can be left off the bill. [Where time comes from](time.md#where-time-comes-from)
5. **What is left to bill stays in view**: for each project, in hours and in money, on the Time page and beside the project. [The Time page](time.md#the-time-page)
6. **The invoice, from that time.** **Make the invoice** opens a draft of that time in the editor: one line per task, at the project's rate, and any other line you add; what your country's rules ask is said before you press **Issue**. Issued, it takes a number that follows the last one and is never given twice; the time it bills is marked as billed, so that the next invoice leaves it out; its PDF/A-3 carries its Factur-X and is kept as it was issued. **Write the mail** prepares the mail to the client, the PDF attached. [Invoices](time.md#invoices)
7. **Until it is paid.** The total is expected in the project's budget on the day it is due, thirty days later unless you said otherwise. When you take in your bank's export, the client's transfer is written on the invoice by itself, with Undo; **Paid…** says it by hand, with its day and how, a part of it too. A wrong invoice is corrected by a credit note, never changed. Every invoice and draft waits in Budgets ▸ Invoices. [Paid, and credit notes](time.md#paid-and-credit-notes), [Budgets](budgets.md)

<figure markdown="span">
  [![The Time page on "Week": the tabs Week, Month and Year, Today, two arrows, the week shown, the filters Project and Area, and Export…; "7 h 15 in all" over a bar per day, stacked in a few calm colours by project; under it, "Done in this period, by area", Admin and Leisure, each with the time spent and its first estimate; then each project's hours, Fernhill Library — website with the time to bill, its amount and Make the invoice, No project and Winter concert; then each stretch of time, newest first, with its day, its length, its task, its project and "not known how".](../assets/screens/time.png){ loading=lazy }](../assets/screens/time.png "Open the picture at full size")
  <figcaption>The week, by project, and what is left to bill.</figcaption>
</figure>

## Set once {#set-once}

**Settings ▸ Invoices**: your country first, then what it asks: your legal form, your name, your identifiers (your SIRET in France); under **More**, your address, your VAT scheme, your bank account, your payment details and your numbering; under **The books**, what you declare and how often; and your hourly rate. Every invoice then carries them. [Settings ▸ Invoices](settings.md#invoices)

Your country's rules decide the rest: Sioul knows those of France, Germany, Belgium, the United Kingdom and Switzerland, and **Elsewhere** leaves every line to you; Spain and Italy are not supported, and Sioul says why. In France, your legal form, your income regime and your VAT scheme are three settings apart. [Your country's rules](time.md#your-countrys-rules)

For a French micro-entrepreneur, the invoice prints « EI » after your name by itself, your SIREN or SIRET, « TVA non applicable, article 293 B du CGI » under the VAT franchise (the VAT per rate once you are liable for it), the date or period of the service, and what it sells, services or goods. For a business client, it adds no discount for early payment, the late-payment penalties at the ECB's rate plus 10 points, and the €40 recovery fee; for a private person, none of them. For a service to a business in another EU country, it prints « Autoliquidation » ("Reverse charge" on an invoice in English) and both VAT numbers, under the franchise too; to a business outside the EU, « TVA non applicable – article 259-1 du CGI ». Before issuing, Sioul says what is missing, such as a business client's SIREN, which micro-enterprises must give from 1 September 2027. Elsewhere, the VAT line and the payment details are yours to word.

Each client can have a profile: their legal name, billing and delivery addresses, identifiers, the language, currency and payment terms of their invoices. **Client profile…** (**Make its client profile…** the first time), on their contact's card or on their project's page, opens the client's card where you are, each field changed in place; **Bill this client**, on their contact's card, starts a draft for them. Without a profile, a client is billed as a business; a profile says when the client is a private person. [Your clients](time.md#your-clients)

With the usual numbering, the year then three digits, invoice numbers start again each January; a numbering that never starts from 1 again goes on from the last one ([Settings ▸ Invoices](settings.md#invoices)).

## For your accountant {#for-your-accountant}

**Billable time, as a spreadsheet (CSV)…**, on the Time page: one project, a stretch of time (this month, last month, from one day to another), one line per task with its hours, its rate and its amount, then the total. A title that came from someone's mail is written as plain text, never as a formula. [A spreadsheet of billable time](time.md#a-spreadsheet-of-billable-time)

**Your receipts book and your declarations**: each payment received on your invoices, on its day, with the client, what you sold, the invoice and how it was paid, totalled by quarter and by year, as a spreadsheet (CSV) and a PDF; for each quarter or month, what to declare to URSSAF and by when, with the contributions estimated, which the Porch shows from the day the declaration can be made until you say it **Declared**. [The declaration](budgets.md#the-declaration)

## On your computer, your phone and your tablet {#on-your-desktop-and-your-laptop}

Time noted on one device is on the others a minute later, and so are the invoices: sealed end to end, through a folder your sync already carries (Nextcloud, Dropbox, Syncthing). There is no server of ours in between. Projects and client profiles travel through the same sharing (until Sioul's lists leave your notes folder, a sync carrying that folder may carry them instead), and so do your clients and what you keep about them, in the part **Clients' files**, between your computers: they are sealed on each computer's disk, and a phone keeps none until its own files are sealed; tasks and events through your calendar's server. One device numbers the invoices, so that a number is never given twice. [Sharing between your devices](sharing.md)

Sioul for Android has shipped with each version since 0.0.2, for 64-bit phones and tablets with Android 9 or later ([Install](install.md#on-android)): the same projects, time and invoices, shared through the same folder when its sync app carries it ([On a phone or a tablet](first-steps.md#on-a-phone)).

## And then it rests {#and-then-it-rests}

Outside your working hours, the Projects and Time pages show the projects for what the hours bring, client projects one tick away ([Projects](projects.md#in-quiet-time)). Being paid by the hour is no reason to work every evening. [Hours](hours.md)

## If your work is code {#if-your-work-is-code}

**The GitHub extension** (Settings ▸ Extensions) brings the issues assigned to you and the reviews asked of you as tasks, into a list you choose, with a read-only token; nothing is written to GitHub. A project's route whose **Words in the subject** name a repository (`fernhill-site`) takes that repository's new tasks into the client's project, and GitHub's notification mail is tied to its task as it arrives. Their time counts as any task's. [Extensions](settings.md#extensions), [Sioul for developers](for-developers.md)

## A day with Sioul {#a-day-with-sioul}

Noa, a web designer in the invented town of Exempleville, and the client Fernhill Library.

- **09:00**, work hours open. On the Porch, the library's lane holds a message about the events page, filed by the library's domain; a review asked on GitHub for `fernhill-site` is a task in the library's project.
- **09:15.** **Now**: "Review: calmer footer", why it comes now, about 20 minutes. **Start**: the timer counts it for the task and its project.
- **11:00**, a call with the library. Afterwards, **Note time** on the project, from when to when.
- **16:30.** The Time page: what is left to bill on the library's project, in hours and in money. **Make the invoice** opens a draft, one line per task at the project's rate; Sioul says what the law asks before **Issue**; issued, it takes the next number; **Write the mail** prepares the message with its PDF, for you to send.
- **17:00**, work ends. **Work done for today**: the project and the Time page wait for tomorrow's work hours.
- **Twelve days later**, you take in your bank's export: the transfer is written on the invoice by itself, with Undo.

## What Sioul will not do for you {#what-sioul-will-not-do}

- Send an invoice, or a reminder to pay, by itself: the mail waits for your **Send**.
- Change an issued invoice: a credit note corrects it.
- Write to GitHub: no comment, label, close or merge.

## With an AI agent {#with-an-ai-agent}

An agent you connect ([Using an AI agent](ai-agent.md)) reads your invoices, your drafts and the year's books while **Invoices and books** is on **Read** in **Settings ▸ AI agents**, and your clients' billing details while **Clients** is.

On **Read and write**, and when you ask, it prepares a draft invoice from a project's time, changes it, and notes that an invoice is paid, with **Undo** in the window. It never issues nor sends an invoice, and declares nothing.

## Not there yet {#not-there-yet}

- **Sending electronic invoices.** From 1 September 2027, a French micro-enterprise, under the VAT franchise too, must issue its invoices to French businesses electronically, through an approved platform (« plateforme agréée »), with the client's SIREN. Each invoice Sioul issues is a PDF/A-3 kept as it was issued, carrying its Factur-X, under the VAT franchise without a VAT number too (your SIREN stands where the standard asks for a tax number), which most platforms take as a file: name your platform in [Settings ▸ Invoices](settings.md#invoices), and upload each PDF there. Sending through your platform from Sioul is not built ([Time and invoices](time.md#not-there-yet)).
- Quotes.

## Why it works this way {#why-it-works-this-way}

- People who work for themselves declare and pay their own taxes, where an employer does it for employees (Milanez & Bratta 2019), and compliance costs weigh most on the smallest businesses (Evans 2003). People with a disability work for themselves more often: 9.1 % of those employed in the US in 2025, against 5.9 % of others (U.S. Bureau of Labor Statistics 2026). So Sioul carries a small business's admin too, from the client's first mail to the paid invoice and its declaration.
- With irregular income, what matters is how long the money lasts: monthly income varied by 39 % over a year of household diaries (Hannagan & Morduch 2015). So a work budget can set aside a share of each payment for taxes as it arrives, and reserves count in weeks of your own spending.

More in [what the research says](../dev/research.md), findings 31 and 44.

## Compared with other apps {#compared-with-other-apps}

Clockify, Harvest, Kimai and Freebe do more for quotes and expenses, and Freebe already makes the electronic invoices France will ask for. Sioul's invoices carry their Factur-X; you upload them to your approved platform yourself. Sioul keeps the whole loop, from the client's mail to the paid invoice, in one window and in files on your devices. The tables, as of October 2026: [Time and invoices](time.md#compared-with-other-apps) and [Projects](projects.md#compared-with-other-apps).

## Yours {#yours}

Your time, your clients and your invoices stay on your device, in plain files: no account to open, no subscription, no server of ours. Sioul is free software (GPL-3.0-or-later). [Privacy and security](privacy-security.md)
