---
description: Budgets, reserves and bank accounts in Sioul - each account until its next income and each budget in words, never in red; payments read from mail, your bank's export files read on your device, what is coming week by week, and your contracts with their notice deadlines.
---

# Budgets and bank accounts

## In short {#in-short}

Money comes and goes by mail: invoices, receipts, payment notices, payouts, tax notices. Budgets tells you where your money stands, in sentences, and keeps three things apart:

- **bank accounts**, where the money is: a current account, PayPal, Stripe;
- **reserves**, where it is set aside: savings accounts;
- **budgets**, what it is for: your duties (rent, energy, food), your leisure, your work, a project.

Sioul reads your bank's export files and the mail about payments, holds them against the payments you expect, and opens with each account until its next income: whether it holds every payment, what is left for everyday spending, its lowest point. It says calmly when a payment did not leave, or when an account may not hold the next one, early enough to move money. It never connects to your bank, never shows red, and never shows offers.

Each payment keeps what the payer paid, the fees kept on the way, and what reached your account. The page has five tabs: **Overview**, which it always opens on and which follows your hours; **Budgets**, every budget, then your reserves, your bank accounts and your contracts; **Movements**, every movement, newest first; **From mail**, every mail about money you kept; **Invoices**, every invoice and draft you made ([Time and invoices](time.md#invoices)). On a phone, slide the row of tabs sideways to reach the last ones.

<figure markdown="span">
  [![The Budgets page on its Overview, beside the tabs Budgets, Movements, From mail and Invoices: "Budgets, December 2026", with its area filter and New budget; each account in sentences, Riverside Bank holding every payment if an expected invoice comes in, "€1,650 is left for everyday spending until it comes in, today.", and what would be missing in January without it, then Kestrel Pay, which "lasts about a week" at your usual pace, each with its last bank update; the balance of Riverside Bank over the days to come as a step line; then each budget in words, Work, monthly, with Open: what is paid, what is not on the account yet, what came in, what is set aside for taxes and contributions, the quarter's turnover, and how it should end on 31 December.](../assets/screens/budgets.png){ loading=lazy }](../assets/screens/budgets.png "Open the picture at full size")
  <figcaption>Each account until its next income, each budget in words.</figcaption>
</figure>

## Protected by default {#what-is-protected}

- **Sioul never logs in to your bank** and holds no bank password: you download your bank's file, and Sioul reads it on your device.
- **Your budgets, your bank's movements and your contracts are plain files** on your device, in Sioul's own folder; until you move Sioul's lists there, they are in your notes folder ([Where Sioul keeps its lists](sharing.md#where-sioul-keeps-its-lists)). There is no server of Sioul's.
- **Between your devices**, they travel sealed through Sioul's sharing, in its part **Projects and money**: the folder and its server can read nothing of them. Before the move, your notes folder's own sync may carry them instead ([Sharing](sharing.md)).
- **Mail is read as a payment only once it passed Sioul's checks**: forged mail, spam, a sender borrowing a bank's or a shop's name, and blocked senders are never read as payments. A payment from someone new and not verified says to check it first: a fake "your payment" is a common trick.
- **An AI agent**, only if you connect one, reads what you opened to it of your budgets, your movements and the mail about money, writes the record of a movement only when you ask, never moves money, and sees account numbers masked ([With an AI agent](#with-an-ai-agent)).
- **No offers**, no comparisons, no "better deals", no advertising, no analytics.

## Budgets {#budgets}

**New budget**:

- **Name**.
- **Counted by**: the month or the year.
- **Its period starts**: on the 1st, or with an income, your pay or a monthly benefit: from one pay to the next, as you live it.
- **Balance to reach** by the end of each period: 0 to break even; more is saving.
- **For**: work, your admin, leisure. It decides the hours the budget is in view ([Hours](hours.md)). None ticked: your admin.
- **Set aside for taxes**, for work: a share of each income, in percent, set aside as it arrives for the declaration, **each month** or **each quarter**. Off until you set it. Paid before the declaration's day, **The same as…** on its row joins it to the bank's line that paid it: counted once, said paid.

What a budget did not spend carries over, as an envelope keeps what is left: money set aside in October for a bill due in December is still there in December.

### At a glance {#at-a-glance}

The page opens with each account, in a few sentences, until its next income: "Until Salary comes in on Saturday 28 November, the account holds every payment. €460 is left for everyday spending, about €25 a day. The lowest point comes on Thursday 26 November, after Rent." A client's payment that may come later is said with its doubt ("If Client A comes in by Friday 20 November, …"), and so is what the account would do without it, when that changes the answer. With no income expected: "At your usual pace, the account and Livret A last about 24 weeks." One chart shows the balance ahead to the next income, zero dashed; the sentences never need it. Sioul does not sign in to your bank: it reads the exports you take in.

This is **Overview**, the tab the page always opens on, and the only one that follows your hours. Each account says when its bank's file was last read: "Last bank update: 3 November."; once that is older than you usually take them in (a week, until Sioul knows your rhythm), it adds, once: "Movements since then may be missing." What is left for everyday spending is what remains after the payments Sioul knows of, until your next income, from the movements taken in so far: never a promise, nor an allowance. The chart always names its account, "My bank, until Saturday 28 November", and the account's name above it chooses another. A work budget that declares says its turnover beside what it sets aside: "Turnover received this quarter, excluding VAT: €6,940, to declare by 1 February 2027."

Each budget then says what remains, in words: "Paid: Rent, Energy." "Still to come: Phone, €19.99, Thursday 12 November." "Food: €180 left until 27 November." Then one sentence about the end of its period, with the savings that cover a gap: "By 30 November, it should end as planned." No percentage, no colour, no bar.

**By area**, as in Mail: the filter at the top shows what your hours say (work's budgets in your work hours, admin's in your admin hours, leisure's in your free time, at meals and at night), and you can tick others for a while; **As the hours say** brings them back. On a device you said is for some areas only, the filter starts with those, and its **?** says so ([What each device is for](hours.md#what-each-device-is-for)). What it leaves out is said in a line: "Work budgets are kept for your work hours." An account that would not hold a payment always shows.

### What is coming {#what-is-coming}

Every payment and every income expected over the next six weeks, or until the income after next, week by week: its day, who, the amount or "about", its budget, where it stands ("expected on…", "announced for…", "not final yet", "if it comes by…"), and what tells of it, together: the mail's invoice, the letter, the contract, the bank's line. **As a month** lays the same on a calendar beside the list, in a window at least 720 pixels wide: on a computer or a tablet, not on a phone. The past year's unusual spending (a repair, a trip) is counted in the forecast as its own line, about so much a month.

Its **⋮**, on a phone too (a long press or a right click open the same menu): **Where it goes…**, **Split…** between two budgets, **Not the same payment** beside one Sioul thinks is probably the same, **The same as…**, and what tells of it, opened.

### A budget, open {#a-budget-open}

**Open**, on a budget's card in Overview, or its row in the Budgets tab, opens it on its words and the end of its period, then its balance by **Days**, **Weeks**, **Months** or **Years**, what is planned dotted, and its movements, newest first. The arrows at the top go to the period before and the period after; **Edit** opens its card, where each field changes in place with **Undo**.

**Add a movement** opens a new movement's card where you are, in this budget ([Movements](#movements)); **Repeats**, under its **+ Detail**, makes it a recurring payment, each month or each year, from the day typed. An amount is negative for money out (`-650`) and positive for money in (`1200`). For what is spent little by little, such as food, see [Daily spending](#daily-spending).

A right click on a line you wrote, or a long press on a touch screen: a task, an event or a note made from it, **Link to…** something that exists, **Change this line…**, **Delete this line** (asked once). If the line changed in the file meanwhile (on another device, or by hand), nothing is changed, and Sioul says so: look at it again.

A budget can be **For** one of your people (a child's pocket money, an account you keep for a parent you help): chosen on its card, it shows on their page ([Your people](contacts.md#household)).

**Delete**, on its card, keeps its lines in the file, as they were written; they no longer count. **Undo** brings the budget back.

## Reserves {#reserves}

**New reserve**, on the Budgets tab under your budgets: its **Name**, its **Balance** on a day, the amount it should **never** go **below**, and the **days** money asked from it takes **to arrive** (0 for a savings account you can move from at once, longer for others).

Each reserve shows its balance today, the days money asked from it takes to arrive when that is not at once, what moved this month, its balance at the end of the year, how long it lasts at this pace above its floor, and how many weeks of your own spending it covers. **Edit**, on its card, changes it.

Which reserve covers which budget is written in the budget file: at the end of each period, a budget's shortfall is taken from its reserve.

## Movements {#movements}

**Movements** lists every movement up to today, newest first, grouped by day (what is still to come is Overview's **What is coming**, or a later day under **More criteria…**): the head's line holds the search (who, your note, the budget, the amount), **Area** (every area until you tick fewer, at any hour), **Accounts**, and **More criteria…**, which narrows it by budget, days, money in or out, amount, and what told of it (the bank, a mail, a recurring payment, your own line), and says how many it holds; **Show all** takes them off. A search finds anything, at any hour. Then each row with its day, who, what moved with its sign, its budget and where it stands in words. There is no running total and no count; a sum shows only when the filters ask a question that has one: "Money in: €2,340 paid, €2,281 arrived."

A row opened shows everything: what was paid, each fee and where it was read, the day it was paid, what told of it (each opens), what it is tied to, and "Told on 5 November; changed on 7 November". Its menu (**⋮**, a long press, a right click): **Change…**, which opens its card, **Where it goes…**, **Split…**, **The same as…**, **Not the same payment**, **Tie to…**, **Its ties**, and its removal. **Tie to…**, on its row, ties it to a contact, a task or a project.

**New ▾ ▸ A budget movement** (on this tab, its first line) opens a new movement's card where you are, the cursor in **What**. The line is read as you type it, the amount and the day at its end: "Bakery −12.40 yesterday" gives who, −12.40 and yesterday, each in its pill; a day typed without its year is the last one that came. Its pills: **Amount**, **When**, **Account** and **Budget**; under **+ Detail**, **Repeats** (each month or each year: a recurring payment of its budget), **Still to come**, **What was paid** (what the payer paid or the price, in the currency it was paid in), **Fees** (a line each, its kind and its amount), **Paid on another day** (when it reached the account later) and **Note**. Enter, or leaving the card, makes it; nothing is made without an amount: its pill's editor opens instead. A recurring payment has no card of its own: the card closes, and the status line says it with **Undo**.

On its card, each field changes in place, with **Undo**. What can change depends on what the movement is made from, and the card says it: a pill that cannot be changed opens no editor, and says why when pressed.

- **your own line**: everything; **Delete**, at the foot of its card, at once with **Undo**, or **Delete…** in its menu, asked once;
- **a recurring payment**: this time's amount and day, its budget, a note; **Not this time** for one month, which is also its card's **Delete**;
- **the bank's line**: its budget, what was paid and its fees, the day paid, a note, who; never its amount, its day nor its account, which are the bank's; **Leave out** for a line of a wrong file, which is also its card's **Delete**;
- **an invoice you sent**, or **a share set aside for taxes**: changed where they are made, the invoice or the budget.

Each change says its effect in one line, "Home holds €12 more for November 2026.", with **Undo**. A movement you took out, opened again, says so, with **Put back**.

### What was paid, the fees and what arrived {#fees}

A payment through PayPal, Stripe, SumUp or a platform such as Malt reaches you less a fee, often later and together with others. Sioul keeps the three amounts, and says the fee inside its payment's row: "Client A · paid €520 · fees €15.43". It reads each fee from the most exact record there is: what you wrote, the processor's export, a fee invoice, the mail's own fee line, or a payout's difference. A published rate (PayPal France: 2.90 % plus €0.35) is only used, said "about", for what is still to come. When the figures do not add up, the row keeps what arrived and says the fees are not known yet: Sioul never makes one up.

### Payouts {#payouts}

With PayPal's or Stripe's own export taken in, a payout is a move between your accounts, which says the payments it carried. Without it, the bank's line named by the processor ("VIR PAYPAL…") carries the payments its mail told of since the previous one, oldest first, as far as its amount goes: "carries 3 payments", the difference being their fees. A payment not on your bank yet waits for the next payout. If Sioul paired them wrongly, **Not a payout** undoes it.

## Mail about money {#mail-about-money}

**From mail** holds every mail about money you kept, on every address, Sent mail included: invoices received and sent, receipts, payment and payout notices, bills, tax notices, the fee invoices of platforms. Each message is read for money once, ever, on your device, and only when its sender, its subject or its attachment makes money possible. Sioul reads, in English and French, what a message says: a payment received or made, an order, a bill, a refund; the amount, and the fee when it states one; who paid, or was paid. Your bank's notice of a transfer you made is a payment made too: when no other payment fits it, it is offered as *probably* the payment of the one planned line of its amount in the six weeks after it, a bill you paid early.

Newest first, the search on top and the filters folded away, as in Movements, each row says what became of it: *the same payment as* a movement already counted (a bill and its debit, a receipt and its card payment, which the message joins by itself, or *probably* so when Sioul is not sure); *part of* a payout; *counted* in a budget; *not counted*, as you said; or *not tied to any movement*, with **Add** and **Not a payment**. Tied or not is a filter of its own, never the default, never counted. **Not a payment** also stops counting mail of the same kind from that sender (its subject, its numbers aside), said once on its row with **Count it again**. When the mail of a payment names one of your contacts, it is tied to them. A line from someone new and not verified says to check it is genuine first, and joins nothing by itself. Forged mail, spam and blocked senders are never read as payments. An amount in another currency is marked "to convert": Sioul does not convert it yet.

Money you received through PayPal or another payment service can count by itself when the service's own message, proven by its signature, gives its transaction number: it becomes a line of that service's account, with no **Add** to press, and its fee says it is not known yet. When you later take in the service's export, the same payment completes that line with its fee, never a second line. This needs one card of that service among your bank accounts; a payment you made through the service stays with the bank's debit that paid it. Its rule is off until you turn it on, on the [Rules](rules.md) page. It counts only messages later than the last day the service's exports you took in cover, and never a request for money. The bank's line of a payout is a move between your accounts when these payments carry it, paid out within ten days of them; otherwise (a later or a monthly payout, one that mixes other money) it stays income, and you leave one of the two out so that the money counts once.

**Add ▾ ▸ A payment, from what the message says**, on a message (in the reader, in Mail's list and on the Porch), and **A payment…** on a paper letter's card turn any message or letter into a payment, whatever Sioul read in it: a new movement's card, where you are, filled from what it says (who, the amount, the day), any budget. The message or the letter stays its source. A payment a message tells is counted once: added again, from another view, by an AI agent or on another of your devices, it stays one line, and Sioul says it is counted already; another part of it, another amount or another day, is a line of its own.

### Mail that counts here {#mail-that-counts-here}

A budget's details hold, folded, **Mail that counts here**: the rules that propose its lines when a message comes. Each is a block of lists, as a project's mail: words of its subject, the sender's domain, and, folded while empty, the sender's address, words of its text, words of an attachment's name; every list filled must hold, any value of a list is enough. Above each block, a list chooses its way, **Money out** or **Money in**, changed at once. Its money mail then waits in **From mail** with this budget, its way, its amount, its label and its recurring payment already filled in, for you to add; nothing is counted without you. A new block proposes money out unless you choose its way before its first value, of the amount the message states; **More conditions…** opens the rule's editor for the rest. Each change is said in the status line with **Undo**, and every block is a rule of the Rules page ([Rules](rules.md)).

The mail rules written in the budget file before become these rules by themselves once every device that shares your rules runs this version: each still proposes its line exactly as it did. Until then they are listed here as their sentences, read-only. The line that says they became rules offers **Undo**: they go back into the budget file as they were, still proposing their lines, and stay there. This card then says so once, with **Make them rules** when you change your mind, which has its own **Undo**.

## The declaration {#the-declaration}

**For the declaration**, in Movements or in Invoices, shows your books for one declaration's period, once a work budget sets money aside for taxes (or says how often it declares) or once you issued an invoice: all your invoices and every work budget that declares, together. On the Porch, **Open the declaration** on a declaration's row opens it at that period. The arrows go to the period before and the period after; **Back** returns to the movements, or to Invoices when you came from there. From the top:

- **What to declare, and by when**: the turnover you received in the quarter or the month, excluding VAT, for each of your activities (each line of an invoice in the activity it is for: a meal served or a night's lodging is a sale for URSSAF, though a service for VAT), with the contributions estimated at URSSAF's rates of the day each payment came, the versement libératoire when you chose it, and the training contribution (CFP): "From 1 October 2026 to 31 December 2026: €6,940 received excluding VAT, to declare by 1 February 2027." A period with nothing received is declared too: "Nothing received from 1 July 2026 to 30 September 2026: declare €0 by 2 November 2026." A payment in another currency waits for what it came to in euros, and says so, never "€0": "$1,000 received: say what it came to in euros." A period in which you gave back more than you received declares €0, and says that what went back beyond is not taken off: Sioul carries nothing over to another period. A day that falls on a weekend or on one of France's national public holidays moves to the next working day, as URSSAF moves it. The DES's tenth working day is counted as the customs count it, Saturdays included and public holidays left out: the days of their published calendar. Once you say when your activity started, your first declaration gathers your first months, as URSSAF asks: declaring each month, the month you started and the three after, by the end of the fourth month after it (a start in March: by 31 July); each quarter, the quarter you started and the next (a start in April: by 31 October) ([Settings ▸ Invoices](settings.md#invoices)). Nothing is said of the periods before your books begin: the day you started, else your first invoice or your work budget's first receipt. The contributions are an estimate: URSSAF counts them when you declare, on its own site.
- **Money paid back**: a refund on a credit note counts with the money it gives back, the invoice's latest payment first: a refund of €1,000 on an invoice paid €900 in September and €100 in October gives back October's €100 first, then €900 of September's. Each part counts with its own payment. Paid back in the same period as that money, it lowers that period. Paid back later, it lowers the period the money came in, as long as that period is not declared: not said **Declared**, and its day to declare by not passed. After, it lowers no period, and the declaration of the refund's own period says to correct the one you made: "URSSAF's sheet says to correct the declaration already made for that money (Third quarter 2026): €300 excluding VAT given back on 8 October 2026, counted in no period here." This follows URSSAF's sheet on turnover as a search summary gave it: check it with URSSAF before you rely on it ([Why it works this way](#why-it-works-this-way)).
- **When you are liable for VAT**: the VAT you collected, month by month (or quarter by quarter, as you set it) and rate by rate: on the payments you received for services, on the invoice's day for goods, and for services too when you chose VAT on debits. "Sioul prepares your VAT return; it files nothing."
- **Services to businesses in other EU countries**: the declaration of each month (DES), with the invoices it covers and its day ([The Porch](porch.md#the-sections)).
- **The quarter's and the year's totals**, until the day shown while the period runs ("Fourth quarter 2026, until 31 October 2026: €2,080 received."), and this year, **where each threshold stands**: "€30,100 counted this year against the VAT franchise's threshold for services, €37,500." Nearing it and passing it are each said once; what asks you to do something (VAT from today or from 1 January, the micro regime's end) stays until it is done ([What reaches you](notifications.md#sioul-s-own)).
- **Declared**: once a declaration's period is over, and each month's DES too, the view shows **Declared**. Press it when you have declared on URSSAF's site (or the customs' for the DES): the status line says "Marked as declared.", with **Undo**, and the line then reads "Declaration: Fourth quarter 2026, declared on 3 February 2027", with **Not declared** if you pressed it too soon, which has **Undo** too. It is your word only: nothing is sent anywhere. Said on one device, it holds on all of them, and the declaration leaves the Porch; when two devices say different things, the latest said counts: a word said on a device that already received the other's is the later one, whatever their clocks say, and two devices that have not exchanged yet go by their clocks.
- **Your receipts book**, below: each payment received, on its day: the client (the invoice's, not your bank's words), what you sold (goods, services or both), the invoice, how it was paid (cash said apart; a receipt no invoice describes is cash when its words say so, "cash" or "espèces") and, when you are liable for VAT, the amount excluding it. A payment no invoice describes still comes from your work budget, at what the client paid, on the day it was paid, even when it reached your bank later. Every euro your bank received counts once, whether your bank showed a payment, you marked the invoice **Paid**, or both; what a bank line brought beyond the invoices it paid (a client who paid too much, a processor's payout carrying other payments) is a receipt of its own, "beyond invoice 2026-031". A refund paid back on a credit note is a line of its own, below zero, on the day the money went back; the declarations count it as **Money paid back** says, above.

**Save the receipts book…** writes the book as a spreadsheet file (CSV: a column for cash, goods and services apart when you sell both, each quarter's total after its days and the year's last) and as a PDF. A payment whose amount paid is not known yet says so, and the totals then read "at least"; a payment in another currency counts once you say what reached you in euros, your bank's line of those euros then being that same payment, never counted again; until you say it, the declaration, the Porch and Overview say what waits ([Paid, and credit notes](time.md#paid-and-credit-notes)). Each declaration also waits on the Porch from the day you can make it, until you say it **Declared** or dismiss it ([The Porch](porch.md#the-sections)). Overview's line beside a work budget that declares (the first one, when several do) says the same, from your books: "Turnover received this quarter, excluding VAT: €6,940, to declare by 1 February 2027."

## Bank accounts {#bank-accounts}

<figure markdown="span">
  [![Bank accounts on the Budgets page: two cards, each with its balance from the bank's file, the budgets it fills, Take in an export…, Rules… and Edit; the first with the reserves that top it up and its last movements folded, the second with its last 6 movements unfolded, each saying where it went and why, with "As the rules say" and ⋮ beside it.](../assets/screens/bank-accounts.png){ loading=lazy }](../assets/screens/bank-accounts.png "Open the picture at full size")
  <figcaption>Each account, the budgets it fills, and where each movement went.</figcaption>
</figure>

A processor's card says how what it receives reaches your bank: "What you receive waits on PayPal until you move it to My bank."

**New bank account**, on the Budgets tab under your reserves: its **Name**, its **Kind** (a bank, PayPal, Stripe, or something else), the budgets it **Fills**, the amount it is **Kept above**, and the reserves it is **Topped up by**, in your order. **Edit**, on its card, changes it; **Take it out**, in its form, keeps its movements in the file, and its budgets no longer count them.

**Take in an export…**, on its card: the file your bank gives (OFX or QFX, CAMT.053, or its CSV), PayPal's activity download, Stripe's balance history, or Revolut's or Wise's statement; what each row says the payer paid and the fee kept is read too. Reading the same file twice adds nothing. Nothing is fetched from the bank itself: you download the file, Sioul reads it. Before any account is made, **Take in an export…** sits at the top of the section, and the file only feeds the watch ([What the movements found](#the-bank-watch)). A payment the file says is not final yet (a card hold) waits apart until the bank's line for it comes. Each movement then goes to a budget by your hand, your rules, or the payment it stands for, and says why ([Where each movement goes](#where-each-movement-goes)).

An extension can bring an account's lines too: on its line in Settings ▸ [Extensions](settings.md#extensions), you choose the bank account of yours each of its accounts goes into. Its lines come after the last export you took in, and a line an export already gave is never counted twice.

An account's card keeps its last movements folded: its line "Its last 35 movements" opens them. **Where it goes**, on a movement's row, offers every budget, whatever the hour. Moved, the movement says what it changes ("Home holds €12 more for October 2026.") and asks once whether that payee's next payments go there too; **Yes, from now on** writes a rule you find under **Rules…**. **⋮** beside it splits it between two budgets, says it is **Not the same payment** as the one Sioul joined it to, or **The same as…** another; each row says what else tells of it.

### Topped up in time {#topped-up-in-time}

Each account is carried to its next income. On the first payment it would not hold above its floor, Sioul says what to move, from which reserve, and by when, counting the days that reserve takes: "Savings: ask for €590 by Thursday 15 October; it takes about ten days, and the rent leaves on 1 November." When asking today is already too late, it says so.

## What the movements found {#the-bank-watch}

A debit that stops does not say so. Sioul holds your bank's movements against the payments you expect, and says, in sentences, on the **Budgets** tab:

- **what has not left**: "Phone (€19.99) has not left the account. Expected around 12 September, not in your bank's movements.";
- **what changed**: "Electricity took €71.40 on 5 September, where €62 was expected.";
- **what may not be held**: an account that would not hold a payment before its next income, with what covers it ([Topped up in time](#topped-up-in-time)), said whatever the hour.

**Reminders**, each once, when work starts: two working days before (**Payments planned: working days before**, in Settings ▸ [Reminders](settings.md#reminders), with a door in the page's ⚙; 0 for none) a payment you make yourself (a planned bill, a tax, a letter's bill, a recurring payment whose card says **I pay it, or ask for it, by hand** under **When it repeats**; `by_hand = true` in the budget file) or an invoice you send (the same mark, on money in), saying whether the account will hold it; a week after a payment that did not leave; five working days before a day the account would not hold a payment, a direct debit too. A direct debit gets no reminder otherwise. They come from a computer or a tablet, never from a phone; on a computer, while Sioul is open or, if you ask, with its window closed (Settings ▸ [Reminders](settings.md#reminders); not on Windows yet).

## Contracts and subscriptions {#contracts-and-subscriptions}

What you are bound to: rent, energy, phone and internet, insurances, health cover, subscriptions, hosting, the bank. Forgotten subscriptions are part of what people with ADHD call the "ADHD tax"; knowing what an insurance covers matters before a legal step.

**Add a contract**, at the end of the Budgets tab: what it is, its name, with whom, your number with them, the recurring payment that pays it, since when, when it renews (each month, each year, or no renewal), the notice it needs, how to stop it (its cancel page, or where to write), and what it covers.

- **Where it stands**, in a sentence: "Renews on Tuesday 1 December; to stop it, the notice must leave by 2 October."
- **The usual notice** for its kind is proposed, with the rule it comes from (in France). Yours is what your contract says.
- **A reminder**, once, two weeks before the last day a notice can leave, for contracts that renew each year. Like the money reminders, it comes from a computer or a tablet, never from a phone.
- **Stop it…**: **Open its cancel page**, or **Write the letter**: a formal draft to its address, with your number, asking for a written confirmation. You read it, sign it and send it. **It has ended** keeps it, faded, as a record.

Recurring payments with no contract yet are listed below, each with **Note it**. A message can become one with **Add ▾ ▸ A contract**, its party the sender.

Sioul never shows offers, comparisons or "better deals": only facts about your contracts.

## Where it is kept {#where-it-is-kept}

In plain files among Sioul's own lists, in `records/` of Sioul's data folder (`~/.local/share/sioul/records/` on Linux): `sioul-budgets.toml` (budgets, reserves, lines, rules, bank accounts), `sioul-bank.toml` (the bank's movements), `sioul-movements.toml` (what Sioul learnt of your payments: which ones are the same, the holds not final yet, your answers), `sioul-contracts.toml`. Readable, editable by hand, versioned with git if you like. Until you move Sioul's lists out of your notes folder, they are at its root ([Where Sioul keeps its lists](sharing.md#where-sioul-keeps-its-lists)). They travel sealed through Sioul's sharing, in its part **Projects and money** (before the move, your notes folder's own sync may carry them instead: [Sharing](sharing.md)); nothing is sent anywhere else.

Budgets show by area as your hours say, as in Mail ([At a glance](#at-a-glance)); every budget can still be chosen for a payment, at any hour. See [Hours](hours.md).

## Going further {#going-further}

### Where each movement goes {#where-each-movement-goes}

In this order:

1. **Your hand**: **Where it goes**, on a movement's row, places it in a budget, or in none.
2. **The same payment as a line already counted**, from mail or by hand: counted once.
3. **Money moved between your own accounts**: in no budget, since the other side is read.
4. **The first of your rules that holds** (**Rules…**, on the account's card): words in the label, money in or out, and where it goes: a budget, the recurring payment it stands for, a reserve, another account. A rule without words takes every movement its way.
5. **The recurring payment it stands for**, by its name or its amount, near its day: the real amount replaces the planned one.
6. **The account's first budget**.

Each movement says why it went where it did.

The budgets count each payment once. Sioul tells which payment a bank's line is, a line already counted, a recurring payment, a letter's bill, an invoice you sent, first by what they share (a direct debit's mandate, an invoice's or an order's number), then by the amount, the day and the payee's name, each kind with its own room: a debit around its day, a card payment a few percent apart for a tip, a client's transfer weeks after the invoice, a refund up to eight weeks later. What it is only probably the same as, it says so. Two invoices paid by one transfer, an order charged in parts, a deferred-debit card's monthly sum and a purchase in instalments are told together, so nothing counts twice.

### Daily spending {#daily-spending}

A recurring payment whose card says **An estimate of what is spent** under **When it repeats** (food, cash; `estimate = true` in the budget file) is an estimate, not a fixed amount, spent little by little: a card payment that stands for nothing else is taken from it, the estimate with the most left first, and only spending beyond it counts more. Real spending is taken from the estimate, never added on top.

### Downloading your bank's file {#downloading-your-banks-file}

Your bank's site can be kept in [Sites](sites.md): Sioul fills your login from Bitwarden, and your security key answers where your bank accepts one. The file you download there is then one **Take in an export…** away.

### In the terminal {#in-the-terminal}

`sioul budgets` prints what the page says, every area at once: each account until its next income, each budget in words, what is coming week by week, the reserves, and the payments mail proposes. `sioul movements` lists every movement with the same filters (`--from`, `--to`, `--account`, `--budget`, `--in`, `--out`, `--min`, `--max`, `--area`, `--search`, `--told-by`, `--page`, `--json`); `sioul movement show`, `add`, `change`, `remove` and `back` make, change and remove one, as the window does; `sioul money-mail` lists the mail about money and what became of it; `sioul receipts --csv` writes the receipts book of the declaration's period, and `sioul books` says your declarations, your VAT, your thresholds and your DES ([Time and invoices](time.md#from-the-command-line)).

### With an AI agent {#with-an-ai-agent}

If you connect an AI agent ([Using an AI agent](ai-agent.md)), it can read what this page says: each account's sentences, each budget in words, what is coming and the reserves, every movement and the mail about money, in the budgets you opened to it; and your books, the payments of the projects and budgets you opened to it only, the thresholds only when nothing is kept from it. It reads your contracts too (with whom, when each renews, its notice, what it covers; never your number with them), while things in no project are open to it. When you ask, it can write, change or remove a movement as the window does, each said in the window with **Undo**, and add or change the rules that say in which budget a bank account's movements count; these are records, never payments: it cannot move money, and it sees account numbers masked.

## Why it works this way {#why-it-works-this-way}

Money does not flow evenly through a month: spending rises when pay arrives, and bills follow it (Stephens 2003; Gelman et al. 2014); people who keep a budget count by their pay rather than by the calendar (Zhang et al. 2022). So the page starts from today's balance and your next income: whether the account holds every payment until then, what is left for everyday spending, and the lowest point.

The same numbers shown in red make people expect worse (Bazley, Cronqvist & Mormann 2021), and lessons in managing money fade within two years (Fernandes, Lynch & Netemeyer 2014). So each budget says in plain words what is paid and what is still to come, with no colour, bar or percentage, and no accounting word to learn.

People forecasting their own money count what will come in and forget what will go out, unusual expenses most of all (Berman et al. 2016; Sussman & Alter 2012). So Sioul makes the forecast itself: What is coming lists every payment expected, in and out, and the past year's unusual spending has a line of its own. A forecast that states its doubt is used better, and trusted more after it errs (Joslyn & LeClerc 2012), so an income not yet certain is shown with its condition.

Arrears grow silently: a debit stops, nothing says so, and nobody looks when accounts go badly (Olafsson & Pagel 2017). Bank alerts cut overdraft charges by a quarter when they came by default (Caflisch et al. 2018), and few people sign up for them on their own. So Sioul reads the bank's own movements, and says when the account will not hold a payment, before it happens, at your next admin window, whichever budgets the hour shows.

A reminder helps most when it names what the money is for (Karlan et al. 2016), and one that ignores the balance can push an account into overdraft (Medina 2021). So a payment you make by hand has one reminder, a few days ahead, saying whether the account will hold it.

A payment is often told by a mail, a letter or an invoice, then by the bank. Sioul keeps them together as one payment and links them itself: keeping records by hand weighs on many people (Rudberg Selin, Unéus & Knudsen 2026), so nothing waits for you to check, and a link that is wrong is undone in one step.

Most people who keep a budget sort money into kinds of their own, from two to one per bill (Zhang et al. 2022), and an expense that fits none of them is the one that escapes (Heath & Soll 1996). So budgets are the kinds you choose, Sioul files every payment, and moving one says what it changes.

Irregular income is common: in a year of household diaries, monthly income varied by about 40 % (Hannagan & Morduch 2015), and getting through a lean month and a large expense together took about six weeks of take-home pay (Farrell, Greig & Yu 2019). So reserves are counted in weeks of your own spending, and a work budget can set aside a share of each payment for taxes as it arrives, as money set apart in an envelope is kept (Soman & Cheema 2011).

A micro-entrepreneur declares what clients paid, before any fee (CGI art. 102 ter), received when the platform or the processor received it, even when it reaches the bank later (BOFiP, BOI-BNC-BASE-20-10-10 §80). So each payment keeps what was paid, its fees and what arrived, and the day it was paid; the budgets count what arrived, the declaration what was paid, and the receipts register lists each payment, never the payout that batched them. Every ledger that handles fees well makes them part of the payment (hledger, GnuCash), and a payout a move between your own accounts; apps without them leave you to split each payment by hand.

The law asks a micro-entrepreneur for a book of receipts in the order of the days they came, each with its client, what was sold, how it was paid (cash apart) and its invoice, totalled each quarter and each year (Code de commerce, L123-28; CGI, art. 50-0, 102 ter and 286; BOFiP, BOI-BIC-DECLA-30-30), and URSSAF asks each month or quarter what was received, a period with nothing too, by a day it moves after a weekend (autoentrepreneur.urssaf.fr). So the book is made from the payments on your invoices, by the day each came, and each period says what to declare and by when, a zero one too, with the contributions as an estimate: URSSAF counts, Sioul prepares, and a day to declare by is a day, never "late".

URSSAF's sheet on turnover, « Déterminer mon chiffre d'affaires », says that a refund made before the declaration lowers it, and that one made after asks to correct the declaration already made. Sioul's research could read that sheet only through a search engine's summary, since URSSAF's site refused automated reading, so a person still has to read the sheet to confirm the rule (finding 82 of [what the research says](../dev/research.md)). So a refund counts with the money it gives back until you say that period is **Declared** or its day passes, and after, the next declaration says what to correct: nothing already declared is lowered behind your back. Sioul cannot see what you sent to URSSAF, so **Declared** is your word, said once on any of your devices.

A small loss feels smaller told with the larger gain it comes with (Thaler 1985; theory, with mixed support). So a fee is said inside its payment's row, never as a row or a total of its own.

People find things again by scrolling the recent past and by searching, far more than by filing (Whittaker et al. 2011; Bergman et al. 2008), and checking recent movements is what people do most with a bank on a phone (Federal Reserve 2016). So Movements and From mail open on the latest, the search on top, the filters folded away, with nothing counted.

A budget's mail rules were written by hand in the budget file, with no page to change them. As rules, they show on their budget and on the Rules page alike, and each still proposes its line rather than counting it: a payment counted without you is the mistake that costs most to find later.

## Compared with other apps {#compared-with-other-apps}

As of November 2026, from each app's own documentation.

✓ documented; **partly**, with a note; ✗ not found in the app's own documentation (for Sioul: not built); ? not confirmed; — not applicable. Sioul's column was checked against its code.

**For everyone**

| | Sioul | YNAB | Actual | Firefly III | GnuCash | Bankin' |
|---|---|---|---|---|---|---|
| Budgets by what money is for; unspent money kept | ✓ | ✓ | ✓ | partly¹ | partly² | partly³ |
| Where each budget stands, in words: paid, still to come, left | ✓ | partly⁴ | ✗ | ✗ | partly⁵ | ✗ |
| Payments expected, matched with the bank's movements | ✓ | ✓ | ✓ | ✓ | ✓ | partly⁶ |
| Says when an expected payment did not leave, or took another amount | ✓ | ✗ | partly⁷ | partly⁸ | ✗ | ✗ |
| Says ahead that an account will not hold a payment, and what to move by when | ✓ | ✗ | ✗ | ✗ | ✗ | partly⁹ |
| Payments read from your mail, counted once | ✓ | ✗ | ✗ | ✗ | ✗ | ✗ |
| Contracts: renewal, notice deadline, a cancellation letter | ✓ | ✗ | ✗ | ✗ | ✗ | ✗ |
| Reads your bank's export files | ✓ | ✓¹⁰ | ✓ | ✓¹¹ | ✓ | ✗ |
| Connects to your bank by itself | ✗¹² | ✓ | ✓ | ✓¹¹ | partly¹³ | ✓ |
| Reports and charts | partly¹⁴ | ✓ | ✓ | ✓ | ✓ | partly¹⁵ |
| Investments, several currencies, double-entry books | ✗¹⁶ | partly¹⁷ | partly¹⁸ | ✓ | ✓ | partly¹⁹ |
| How the account stands until your next income: what is left, the lowest point | ✓ | ✗ | ✗ | ? | partly²⁰ | partly⁶ |
| What is coming: every payment expected, in and out, by date | ✓ | partly²¹ | partly²² | ? | partly²³ | partly²⁴ |
| One payment with all that tells of it: mail, letter, contract, bank line | ✓ | partly²⁵ | ✗ | partly²⁶ | partly²⁷ | ? |

1. By the kind of budget: a fixed amount each period is gone at the next one; "add money … every month" makes it grow.
2. A budget sets planned amounts per account and period against the actual ones, in reports.
3. Budgets by category of spending; carrying over is not described.
4. Progress bars in colours against a target; red when spending exceeds what is available.
5. A budget report sets the planned against the actual.
6. A forecast of the end-of-month balance.
7. A schedule whose date has passed without its payment shows "missed" (from its source code); amounts matched "approximately" within 7.5 %.
8. Subscriptions have a minimum and a maximum amount, and a box on the front page "will tell you how you're doing".
9. A notification before an overdraft, and the end-of-month forecast.
10. On the web and on an iPad, not on phones.
11. Through the Data Importer, installed beside it.
12. You download the file from your bank, and Sioul reads it on your device. An extension can bring an account's lines; none is in Sioul's list.
13. German banks through HBCI/FinTS, and banks that speak OFX.
14. Each budget's balance by days, weeks, months or years, and the balance ahead until the next income.
15. Budget history, and this month against last month, in Bankin' Plus.
16. An amount in another currency is marked, not converted.
17. Investment accounts kept as tracking accounts; another currency in a separate budget.
18. Reports include investment accounts.
19. Savings and stock accounts, in Bankin' Plus.
20. A "Projected Minimum" balance in each register's summary bar.
21. Scheduled transactions, at the top of each account's register.
22. Schedules in the register, up to a length you choose.
23. Scheduled transactions, created or reminded a chosen number of days ahead.
24. The upcoming operations that some banks send (ING France, Crédit Mutuel).
25. One photo per transaction; no PDF.
26. Attachments, on transactions among other things.
27. One linked file or web address per transaction.

**For technical readers**

| | Sioul | YNAB | Actual | Firefly III | GnuCash | Bankin' |
|---|---|---|---|---|---|---|
| Where your money's data lives | plain files on your device | YNAB's servers | your device and your server | your server | a file on your computer | Bankin's servers, in Europe |
| Needs an account with the maker | no | yes | no | no | no | yes |
| Encrypted end to end between your devices | ✓¹ | ✗² | partly³ | — | — | ✗ |
| Export formats read | OFX, QFX, CAMT.053, CSV, PayPal, Stripe, Revolut, Wise | CSV, OFX, QFX, QIF | CSV, QIF, OFX, QFX, CAMT | CSV, CAMT.053 | QIF, OFX, QFX, CSV, MT940, MT942, CAMT.052 and more | — |
| A file read twice adds nothing | ✓ | ✓ | ✓ | ✓ | ✓ | — |
| A bank line matched to what was expected | a reference first (the bank's id, a SEPA mandate, an invoice number), then amount, days apart and name: sure, probable or apart | the same amount within 10 days | a schedule within 2 days; an import by the same amount within 7 days, the same payee first | a rule, the amount between a subscription's minimum and maximum | a score of amount, date, cheque number and words | ? |
| Bank connections through | none | Plaid, MX | Enable Banking, SimpleFIN, Pluggy.ai, Akahu; GoCardless⁴ | GoCardless, Enable Banking, SimpleFIN, FinTS and others | AqBanking (HBCI/FinTS), OFX | its own (Bridge, licensed by the ACPR) |
| Free software | ✓ GPL-3.0+ | ✗ | ✓ MIT | ✓ AGPL-3.0 | ✓ GPL | ✗ |

1. XChaCha20-Poly1305, with a key made from your passphrase by Argon2id; once you switch **Projects and money** on.
2. Encrypted at rest and in transit on YNAB's servers; end-to-end encryption is not mentioned.
3. Optional; bank-sync tokens are not covered, and the copy on your device is not encrypted.
4. Listed as "not accepting new accounts".

Others do more in places: YNAB, Actual, Firefly III and Bankin' connect to the bank by themselves, and GnuCash does for German banks; GnuCash and Firefly III keep double-entry books, investments and several currencies; the four budget apps make fuller reports, and their phone apps have more use behind them; PocketSmith, not in the table, forecasts each account's balance for every day, years ahead. What Sioul adds is the account said until your next income, each payment kept with the mail, letter and contract that tell of it, the watch in sentences, and your contracts with their notice deadlines, all without a bank connection.

**Fees, payouts and the mail about money**

| | Sioul | hledger | GnuCash | Firefly III | YNAB | Actual | PocketSmith |
|---|---|---|---|---|---|---|---|
| A payment keeps what was paid, its fees and what arrived | ✓ | ✓¹ | ✓² | partly³ | partly⁴ | partly⁴ | ? |
| A processor's payout is a move between your accounts | ✓ | ✓¹ | ✓² | ✓ | ✓⁵ | ✓⁵ | ? |
| A payout tied to the payments it carried, without the processor's file | ✓ | ✗ | ✗ | ✗ | ✗ | ✗ | ? |
| Every mail about money kept, each saying what became of it | ✓ | ✗ | ✗ | ✗ | ✗ | ✗ | partly⁶ |
| The turnover to declare, by the day paid, and the receipts book from your invoices' payments | ✓⁷ | ? | ? | ? | ? | ? | ? |

1. Its PayPal rules write three postings per payment: the gross, the net, the fee; the withdrawal is a transfer between two accounts.
2. A transaction of several splits, a payment's deductions among them.
3. A split transaction of several parts; no field for a fee.
4. A split by hand, with a fee line; no field for a fee.
5. A transfer is a pair of transactions between two of your accounts.
6. Its attachment inbox keeps receipts waiting for their transaction.
7. France's rules: the declaration of each period per activity, with its day and the contributions estimated; for an issuer liable for VAT, the VAT collected; the VAT franchise's thresholds and the micro regime's ceilings, each step said once; the DES. Prepared, never filed.

??? info "Sources"
    Read on 8 October 2026; the rows on the next income, what is coming, a payment's sources and matching, on 4 November 2026.

    - **YNAB**, its help centre (glossary, progress bars, file import, direct import in Europe, scheduled transactions, overspending, and its index), its security page and its prices: <https://support.ynab.com/en_us/ynab-glossary-a-guide-BJd80SORq>, <https://support.ynab.com/en_us/progress-bars-a-guide-SkDEhot09>, <https://support.ynab.com/en_us/file-based-import-a-guide-Bkj4Sszyo>, <https://support.ynab.com/en_us/direct-import-in-europe-Syae1z_A9>, <https://support.ynab.com/en_us/scheduled-transactions-a-guide-BygrAIFA9>, <https://support.ynab.com/en_us/overspending-in-ynab-a-guide-ryWoxEyi>, <https://support.ynab.com/llms.txt>, <https://ynab.com/security>, <https://www.ynab.com/pricing>
    - **Actual Budget**, its documentation on budgeting, importing, bank sync, rules, schedules, sync, installing and reports, and its repository (`schedules.ts` for "missed"): <https://actualbudget.org/docs/budgeting/>, <https://actualbudget.org/docs/transactions/importing>, <https://actualbudget.org/docs/advanced/bank-sync>, <https://actualbudget.org/docs/budgeting/rules/>, <https://actualbudget.org/docs/schedules>, <https://actualbudget.org/docs/getting-started/sync>, <https://actualbudget.org/docs/install/>, <https://actualbudget.org/docs/reports/>, <https://github.com/actualbudget/actual>
    - **Firefly III**, its documentation on budgets, subscriptions, file imports and data providers, and its repository: <https://docs.firefly-iii.org/how-to/firefly-iii/finances/budgets/>, <https://docs.firefly-iii.org/explanation/financial-concepts/budgets/>, <https://docs.firefly-iii.org/explanation/financial-concepts/subscriptions/>, <https://docs.firefly-iii.org/how-to/data-importer/import/file/>, <https://docs.firefly-iii.org/tutorials/data-importer/data-providers/>, <https://github.com/firefly-iii/firefly-iii>
    - **GnuCash**, its features page, its manual on importing and on preferences, and its guide's chapter on budgets: <https://www.gnucash.org/features.phtml>, <https://www.gnucash.org/docs/v5/C/gnucash-manual/trans-import.html>, <https://www.gnucash.org/docs/v5/C/gnucash-manual/set-prefs.html>, <https://code.gnucash.org/docs/C/gnucash-guide/chapter_budgets.html>
    - **Bankin'**, its own description in Apple's App Store (its help centre could not be read), its Plus and Pro page and its home page: <https://apps.apple.com/fr/app/bankin-la-meilleure-app-pour-g%C3%A9rer-mon-argent/id447040033>, <https://bankin.com/fr/pluspro.html>, <https://bankin.com>
    - **Added on 5 November 2026**, for fees, payouts and the mail about money: hledger 1.19's manual, the PayPal example, <https://hledger.org/1.19/csv.html>; GnuCash's guide, simple and split transactions, through a search summary, <https://code.gnucash.org/docs/C/gnucash-guide/txns-registers-txntypes.html>; Firefly III's split transactions, as the generated client documents them, <https://docs.rs/crate/firefly-iii/latest/source/docs/TransactionSplit.md>; YNAB's split transactions, through a search summary, <https://support.ynab.com/en_us/split-transactions-a-guide-SJLEKwY0q.md>; Actual's transfers and splits, in its documentation as read on 4 November; PocketSmith's attachments, as read on 4 November for the budgets' research.
    - **Added on 4 November 2026**: YNAB on matching and photos, <https://support.ynab.com/en_us/approving-and-matching-transactions-a-guide-ByYNZaQ1i>, <https://support.ynab.com/en_us/add-context-to-transactions-HyCpTR4bg>; Actual's matching in its repository, `packages/loot-core/src/server/accounts/sync.ts`; Firefly III's attachments, <https://docs.firefly-iii.org/api/storeattachment/> (through a search summary); GnuCash's register, <https://www.gnucash.org/docs/v5/C/gnucash-manual/gui-acct-reg.html>, its scheduled transactions and linked documents, through a search summary, <https://code.gnucash.org/docs/C/gnucash-manual/trans-sched-slr.html>, <https://code.gnucash.org/docs/C/gnucash-manual/trans-assoc.html>, and its matching, `gnucash/import-export/import-backend.cpp` at <https://github.com/Gnucash/gnucash>; Bankin' on upcoming operations, through a search summary, <https://support.bankin.com/hc/fr/articles/360027356511-Op%C3%A9rations-%C3%A0-venir>; PocketSmith's forecast, <https://www.pocketsmith.com/features/budgets-and-planning>

## For technical readers {#for-technical-readers}

**Files.** `sioul-budgets.toml` (budgets, recurring payments, lines, reserves, covers, mail rules, bank accounts, their rules and your single choices), `sioul-bank.toml` (each account's movements by the bank's own id, its newest balance), `sioul-movements.toml` (which payments are the same, the holds not final yet, your answers), `sioul-contracts.toml`: TOML in `records/` of Sioul's data folder (at the root of your notes folder until Sioul's lists move), written with their comments kept. Messages you said are not payments are listed in `~/.local/state/sioul/money.toml` on Linux. Amounts are kept in whole cents, so sums never drift, and amounts written in every national style are read ("1 234,56 €", "€1,234.56", "(62.00)").

**Exports.** OFX 1.x (SGML) and 2.x (XML), by each movement's `FITID`; ISO 20022 camt.053, versions 001.02 to 001.08 (booked entries, the closing booked balance, names under `Pty`); a bank's CSV, its header found by its words, with `;` or `,`, decimal commas, debit and credit apart or not, and a balance written above the table; PayPal's activity (each row's net, with its gross and its fee when they add up, kept beside it in `sioul-movements.toml`; pending, refused and memo rows left out, and rows in another currency than most of the file's); Stripe's balance history (its Amount and Fee too); Revolut's statement (its fee on top of its amount) and Wise's (its total fees inside it), as each file's running balance shows; CAMT.053's charges when the bank says they are inside the entry. A movement without an id gets one made from its day, amount and label: a file read twice adds nothing.

**From one income to the next.** An account's balance is the bank's last one with the lines read after it, carried with every movement expected (planned, announced, a card hold) to its next income: money in that is neither a move between your accounts nor a refund, worth a fifth of the largest coming and €50 at least, your regular income among them when one recurs (the pay, the benefits), else the first; never a payment a message says you received already, which is in and waits for nothing. A recurring or announced one is sure, a planned line or an invoice of yours is said with its doubt. When the income is expected today, what is left is said without a per-day amount. Left for everyday spending is the lowest point above what the account keeps, less the past year's unusual spending for those days: the payments standing for no recurring one, three times the usual payment and €50 at least, per month. With no income within two months, the account and its savings are counted in weeks of your payments of the past thirteen weeks. A budget's end is judged at the middle pace of its past periods once it has three with unplanned movements; before that, what has come in or left beyond the plan is weighed against the part of the period gone, and what is ahead or behind today is carried to the end. Within 5 % of what the period moves (and never closer than 10), it ends as planned.

**The watch.** A payment is not seen when its days (three before to seven after) passed inside what its account's exports cover with no line for it. "Took another amount" means more than 5 % and €2 apart. A top-up is rounded up to ten and asked as many days ahead as its reserve takes. The budgets' filter is kept on each device, in `~/.local/state/sioul/budgets-view.toml`, and a copy of the money movements made from your files in `~/.cache/sioul/money-books.json`, made anew whenever a file changes: neither is shared, and deleting them loses nothing.

**Mail.** Only mail that passed the authentication checks is read for payments ([Every message checked](privacy-security.md#every-message-checked)): never mail set aside (forged, spam, a borrowed name, a blocked sender), nor the review queue. Payments are read by rules, in French and English, from the subject and the start of the text; a share capital in a legal footer is never taken for an amount. Each message is read for money once, ever, into a money index on the device (`~/.cache/sioul/money-index/`, never shared), opened only when its sender's domain is a processor's, a mail rule names it, its subject holds a payment's word or an amount, or an attachment is named like an invoice; on 20,000 stand-in messages, its first reading took 1.4 s on a computer.

**Sealed between devices.** With **Projects and money** on, each change to the four files is sealed with XChaCha20-Poly1305 (a random 192-bit nonce each), bound to the device that wrote it, its place and its time, under a key made from your passphrase by Argon2id (64 MiB, three passes) and kept in each device's keyring ([Sharing](sharing.md#what-it-protects-and-what-it-cannot-hide)).

**The AI agent.** Its `budgets`, `movements`, `get_movement` and `money_mail` tools read through the same views as the window, in the budgets opened to agents, and mask IBANs ("[IBAN …0189]"); `add_movement`, `update_movement`, `delete_movement` and `same_movement` write as the window's acts do, each said in the window with Undo, never a payment. Its `books` tool reads the books, leaving out and counting what is kept from it.

**The books.** Made from your invoices' payments, each read in one place, a credit note's below zero, the "paid" of an invoice made before November 2026 on its bank line's day when your bank showed it, its refund placed by that day too, and from your work budgets' receipts that no invoice describes, a movement that an invoice's payment came from counted once; the declarations, the VAT summary, the thresholds and the DES follow France's rules, kept as dated data (`crates/sioul-core/data/invoice-presets/fr.toml`), which a rate or a threshold of your own in `[invoice]` replaces from a day ([Settings ▸ Invoices](settings.md#invoices)). A day to declare by is the last day of the month after the period, moved past a weekend; the DES's, the 10th weekday of the next month. A declaration or a DES you said **Declared** is written in your invoices' life files too (`[[declared]]`, with the day you said it; **Not declared** takes it back, each word dated after the latest its device has read for that declaration, whatever its clock says), so that it leaves the Porch on every device, and a refund after it is said as a correction. A threshold's step, once told, is written in your invoices' life files (`[[told]]`), which travel with **Drafts and invoices**, so that no device tells it as new again: with sharing on, only a computer that shares **Drafts and invoices** tells them, once it has exchanged its files since it started. What asks you to do something is told again each time Sioul starts, until it is done. Only France's thresholds are watched: Germany's are not, until research says how they count.

**Contracts.** The usual notices proposed are France's: three months for a tenant (one in a furnished flat or a tight area); one month for insurances and health covers after their first year (loi Hamon); at most ten days for phone and internet after twelve months; none for energy (art. L224-13 of the consumer code). Online, a cancel button has been required since 1 June 2023 (loi 2022-1158).
