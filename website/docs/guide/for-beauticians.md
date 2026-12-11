---
description: Sioul for beauticians - a Planity salon's appointments and clients through an unofficial extension, your hours as the salon's, the stock of what you use and resell, gift cards sold by mail turned into tasks that plan their card, envelope and stamp, and a day lived with it. What not to write where a server reads it, what Sioul will not do, and what is not there yet.
---

# Sioul for beauticians {#for-beauticians}

"My salon's agenda lives in Planity, my gift cards sell by mail, and my stock lives in my head."

Sioul reads a Planity salon's appointments and clients into a calendar and an address book of yours, keeps count of what you use and resell, and turns each gift card sold by mail into a task that plans what it uses. This page strings the places that do it into one setup and one day; each step ends with the page that says the rest.

## Set it up, once {#set-it-up}

!!! note "An independent extension, not yet proven"
    The Planity extension is not Planity's: it is an independent, unofficial, read-only client, which Planity neither makes nor supports, and a change at Planity can stop it until a new version follows. Its authors tried it against recorded answers; it has run with a real Planity Pro account, on a computer and a phone, since 26 November 2026. [What is built, and how far it was tried](status.md#extensions)

1. **Planity's appointments and clients.** Settings ▸ Extensions ▸ **Planity appointments (unofficial)** ▸ **Enable**. Its form, Sioul's own, asks the salon's Planity Pro email, its password, and its **iCal private link**, which the form says where to find in Planity Pro; only a token to renew the sign-in and that link are kept, never the password. Then the calendar the appointments go into, and the address book the clients go into. The appointments come read only, the last two years and the next hundred and twenty days, each with its services as categories ("Planity, Coupe, Couleur") and tied to its client's card; the clients of recent appointments come with their phone and email, and Sioul only adds to that address book, never deletes a card. [Extensions](settings.md#extensions)
2. **Whose it is, what for, and busy.** The appointments' calendar is yours, for work, and its events count as your busy time, as the extension suggests: the plan keeps your appointments' time and lays your admin in the gaps, and their reminders wait for your working hours. All three are on its row in Agenda ⚙ ▸ Your agendas. [Several agendas](agenda.md#several-agendas)
3. **Your hours are the salon's**: in **Settings ▸ Hours**, your working hours as its opening hours, and an afternoon for your own admin. [Hours](hours.md)
4. **Clients who call.** Their cards are in one of your address books, so they are your contacts: their calls follow the usual rule for your contacts, in **Settings ▸ What reaches you**, on each phone that screens calls. [What reaches you](notifications.md#by-person), [Calls](calls.md)
5. **Your stock.** **Supplies** ▸ **New supply**: the gift cards printed in advance, envelopes, stamps; the products you resell, with a **Reselling price**; what you use up (wax, cotton), in its unit. **Low at** says when it is low; **Usually bought by**, how many an order brings. [Supplies](supplies.md)
6. **A gift card sold by mail becomes a task.** A project "Gift cards"; on its page, **Mail that comes here by itself** ▸ a block on the shop's sender and the words of its sale's subject ("New sale"), then **⋮ ▸ Make a task of each message…**: "Send a gift card", asked three business days after the sale. From a sale's message, **⋮ ▸ Make a task of mail like this…** does it all in one form, with the supplies (one card, one envelope, one stamp), which count as planned at once. Only mail whose sender is proven makes a task; the block and its task are rules of the **Rules** page too. [A task of each message](projects.md#a-task-of-each-message), [Rules](rules.md)
7. **When cards run low**, "Resupply: Gift cards" is made once, in the list you chose under **Supplies ⚙**; ticked done, it asks how many came in. [When one runs low](supplies.md#when-one-runs-low)

## What not to write where a server reads it {#what-not-to-write}

An allergy, a skin reaction or a contraindication you note about a client is health data ([What counts as health data](health-data.md#what-counts)). A contact card's notes and an event's description are read in clear by the server that keeps them, and the Planity extension brings each booking's note into its event: write none of these there, in Planity's notes or in Sioul's. Sioul has no client's file in its window yet.

## A day with Sioul {#a-day-with-sioul}

Camille, a beautician at an invented salon of Exempleville, takes appointments in Planity and sells gift cards on the salon's website.

- **08:45.** **What comes**: today's appointments in Camille's own agenda, each card saying "From Planity"; the gaps between them are free time the plan can use.
- **09:00**, the salon opens. Overnight, three "[New sale] Gift card 50 €" came: three tasks "Send: Gift card 50 €", each asked three business days on, each planning a card, an envelope and a stamp. **Supplies** says "Gift cards: none left", in the same quiet colour as the rest, and "Resupply: Gift cards" is in its list.
- **11:30**, a free half hour. **Now** gives one of the gift cards; the sale's message is one press away in its ties, everything to print in it. **Done**: "Used 1 Gift cards, 1 Envelopes, 1 Stamps."
- **14:00.** A client who booked through Planity calls: the phone rings, since the client is one of Camille's contacts.
- **19:00**, the salon closes. **Work done for today**; tomorrow's appointments wait for work hours, and none reminds Camille in the evening.

## What Sioul will not do for you {#what-sioul-will-not-do}

- Book, move or cancel a Planity appointment: the extension reads, and nothing goes back to Planity ([A calendar an extension fills](without-sioul.md#a-calendar-an-extension-fills)).
- Send clients reminders or texts.
- Take a payment.
- Keep a client's allergies, skin reactions or contraindications in a card or an event (above).

## Not there yet {#not-there-yet}

- **A client's file** in the window, for notes about a client that no server reads.
- **Which gift card was used** at which appointment.
- **Tried for real**: a route that makes tasks, with one real sale's mail.
