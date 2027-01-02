---
description: Sites in Sioul - the secure mailboxes of banks and offices, chats and video calls, logged in once, their notifications kept for your hours; your security key and Bitwarden inside them; compared with other apps that keep web services in one window.
---

# Sites

## In short {#in-short}

Some mail never leaves its website: a bank's secure mailbox, the hospital's, the tax office's, the health insurer's. Chats, video calls and dating sites live in the browser too. The Sites page keeps them pinned and logged in, apart from your usual browser, and holds their notifications until the hours you keep for them. Your security key works inside them, and Bitwarden fills their logins when you ask.

These secure mailboxes exist because ordinary mail was not private enough for a bank's or an office's letters. Their answer was to make you come to them, each with its own login and its own code, while your mailbox gets, at most, a note that something is waiting. Sioul keeps them here, in one place, so that you no longer watch them one by one; and its encrypted mail is there so that such letters can come back to you as mail, sealed for you alone ([Why Sioul encrypts mail](privacy-security.md#why-sioul-encrypts-mail)).

<figure markdown="span">
  [![The Sites page: its name, a funnel, a sort button and « that folds the list; the sites for these hours, Studio chat with a dot for its news and Video calls, then "Other hours: 3" opened on Riverside Bank, Tax office and Health cover, shown muted; Pin a site, Usual sites and the page's settings under the list; on the right, "A site, on the left."](../assets/screens/sites.png){ loading=lazy }](../assets/screens/sites.png "Open the picture at full size")
  <figcaption>Secure mailboxes and chats, logged in once.</figcaption>
</figure>

## Protected by default {#what-is-protected}

- Your sites live apart from your usual browser, in a browser of Sioul's own: what they keep (logins, cookies, files) stays there.
- A site is pinned only at an `https://` address: what you type there is encrypted on its way.
- The microphone, the camera and screen sharing stay off for banks, offices and other secure mailboxes until you turn them on; a site that asks while they are off is refused, and the status line says where to turn them on. Your location is never given to any site.
- Each site's icon is asked of the site itself, never of an icon service that would learn which sites you keep.
- Your security key signs in for the site that asks, which Sioul's dialog names; its secrets never leave the key.
- Bitwarden: Sioul reads your vault itself and never writes to it. Your master password and your keys are never kept, and a login is filled only when you ask.

## Pinning a site

- **Usual sites ▾** opens the sites people usually keep, about 400 of them: for France, Canada (with Québec) and the United States (state by state where it matters), by group: offices, banks, energy, phone and internet; and, whatever your country, chats, video calls, social networks, dating. Each group starts with **All of them**, which pins the whole group at once; a site already pinned is ticked and left as it is. Elsewhere, pin your offices and your bank by hand.
- **Pin a site** opens a new site's card where you are, the cursor in its first line: a known site's name or a word of it ("ameli", "proton"), or any address that begins with `https://`. Enter pins it. A known site comes with its address, type, categories and what it is for; an address typed by hand is named by its site, and is for what its type is for. Another address is refused, and so is a site already pinned, each said in the status line.

You log in once, on the site itself. Sioul keeps you logged in; it never stores the site's password itself.

On Android, a site opens in Sioul too, in a screen of its own, or in your browser where the device cannot carry it: see [On a phone or a tablet](#on-a-phone-or-a-tablet). The sites you pinned on a computer come with the settings when you [share between your devices](sharing.md).

## The list

- **The sites for these hours** come first. The others fold under one line, "Other hours: 3", opened with a click. See [Hours](hours.md).
- **Your order**: a site's menu ▸ **Move up**, **Move down**. The sort button groups them **by type** instead.
- **The funnel** ("Which sites") filters by what a site is for (work, your admin, leisure), by its type, or by one of your categories; **Show every site** undoes it.
- **Each site's own icon** is asked of the site itself, never of an icon service that would learn which sites you keep.
- **The list folds to its icons** when you want more room for the site.

## A site, open

When a site is open, a row above it holds: back, reload, the site's name, **Real time** when the site is a chat (its notifications at once), the camera button while the site has a call ([Calls](#calls)), **Silence its sounds**, **Fill the login** (from Bitwarden, below), and the site's menu, ⋮.

## When a site refuses Sioul {#when-a-site-refuses}

Some sites' protection services refuse Sioul's browser while your usual browser gets in: the page fails, or a chat loads and then says it cannot connect. Sioul notices it and says it once, in a band above the site, with three steps:

- **Reload without the cache**: loads the site afresh, without what it stored to start faster.
- **Check from Sioul**: asks the site once from Sioul itself, without its browser. If the site answers, the band says that it refuses Sioul's web engine, not your connection, and how that engine is updated on your system: with the system's updates on Linux, with a newer Sioul on Windows, on macOS and in a Flatpak or an AppImage.
- **Open in your browser**: opens the site there, and keeps opening it there on this device until Sioul's web engine changes; **Open it in Sioul** takes it back.

The Sites page's settings (⚙) name the web engine. On a phone, the line under the bar says it, with **Open in the browser**.

## A site's menu

The ⋮ of the site open, or a right click on any site of the list:

- **its type**: personal spaces (secure mailboxes, client areas), chats, video calls, social networks, dating and friendship, other sites;
- **Its ties**: what the site is tied to, as a chain ([Ties](ties.md));
- **Keep it open, to hear from it**: chats are kept open by default; another site is loaded when you first open it, and can tell of its news only from then on. What it costs, hidden: a site kept open keeps working a little while you look elsewhere or Sioul sits in the tray (the browser slows its timers, once a second, then once a minute), so its notifications come; a site not kept open is put to sleep a minute after you leave it, uses no processor until you come back, tells of no news meanwhile, and wakes at once where you left it, without loading again. Turn it on for the sites you wait to hear from, and off for the others;
- **For** ▸ work, your admin, leisure, or several (unsaid, it follows the site's type);
- **Microphone, for calls**, **Camera, for calls**, **Sharing the screen, for calls**: on for chats, video calls and dating sites, off for the others until you turn them on;
- **Devices for calls…**: the camera, microphone and speaker that calls use, from your system's list;
- **Move up**, **Move down**, **Link to…** a task, a note, a contact or a project;
- **Choose a login…**, in the menu of the site open: any login of your Bitwarden vault ([below](#logins-from-bitwarden));
- **Name and address…**: the site's card, where each field changes in place with **Undo**: its name, its address, its type and what it is for, then under **+ Detail** your own categories ("Bank", "Health"), **Opened for** one of your people, for an account you open for them ("Odile's ameli account": it shows on their page, [Your people](contacts.md#household)), the addresses whose mail announces its news, and its switches (the ones of this menu, **Its notifications at once**, **Reading the clipboard**, **Let it go after an hour hidden, to save memory**). **Open**, on its bar, opens the site; **Delete**, at its foot, removes it as **Remove this site** does, with **Undo**;
- **Remove this site**: it leaves Sioul; nothing changes on the site itself.

<figure markdown="span">
  [![A site's menu open, from top to bottom: the six types (Personal spaces, Chats, Video calls, Social networks, Dating and friendship, Other sites) with "Chats" ticked; Its ties; Keep it open, to hear from it; For ▸; Microphone, Camera and Sharing the screen, for calls, all three ticked; Let it go after an hour hidden, to save memory, not ticked; Reading the clipboard, ticked; Devices for calls…; Move up; Move down; Link to…; Copy the link; Name and address…, the last one in view.](../assets/screens/sites-menu.png){ loading=lazy }](../assets/screens/sites-menu.png "Open the picture at full size")
  <figcaption>Everything about a site, in its menu.</figcaption>
</figure>

## On a phone or a tablet {#on-a-phone-or-a-tablet}

On Android the Sites page is the computer's: **Pin a site**, **Usual sites ▾**, the sites for these hours first, the funnel and the order, each site's icon and its news, and a site's menu at a long press (its type, what it is for, its place in your order, **Link to…**, **Name and address…**, **Remove this site**). Under each site's name, a line says where it opens.

- **In Sioul**: a tap opens the site in a screen of Sioul's own, over the window, one site at a time. A slim bar stays in sight: back, the site's name and the host of the page shown (the page actually loaded, never one only asked for), reload, and a menu with **Fill from Bitwarden** and **Choose a login…** (once your Bitwarden account is set, [below](#logins-from-bitwarden)), **Open in the browser**, **Share the page's address**, **Find in the page** and **Close**. When the page shown is another site's (a sign-in provider, a link that went elsewhere), its host comes first, in bold, and the site's name moves under it: "from *your site*". Back goes back in the site, then closes it. A notice, a reminder, a share, the card on the home screen or Sioul's icon closes the site and shows what you tapped at once; the site stays logged in, and opens again from the list. Coming back through the recent apps instead shows the site as you left it. Turning the tablet, or sharing its screen with another app, keeps the page. A message or a question from the page shows over it with the site's address as its title, and **Close this site** is always there.
- **Logged in once**: every site shares one store on this device, as on a computer; what a site embeds from other sites keeps no cookie, so they cannot follow you from one site to another. A site you leave and open again is still logged in, after Android closed Sioul too. The logins never leave the device: neither a backup nor a move to a new phone takes them. A site that keeps you logged in only while its page is open asks again after its screen closes.
- **Files**: a site's upload goes through Android's file chooser, and only a file another app lends reaches the site: Sioul's own files never do; Before any download, Sioul asks: the file's name (you can change it), its size when the site says it, the site it comes from, and where it goes, **Downloads** or **A folder I choose…**; **Cancel** saves nothing. Then Sioul fetches it itself, with the site's login: a line under the bar follows it, with **Open** once it is there. Your login never goes to another app, nor to another address the file is sent from. A file a site makes for a form, a link that works only once, or a file the page makes itself cannot be asked for again: the line says so, with **Open in the browser**.
- **Windows and links**: a sign-in window a site opens when you tap shows over its page, and goes when the sign-in is done. A link you tap to another site opens in your browser, and so does a link that opens a new tab on another site. A link the site first sends through its own address (as many webmails do) stays in Sioul: the other site's address then shows in bold above the page, with "from *your site*" under it.
- **Logins from Bitwarden**: **Fill from Bitwarden** fills the page at once when your vault is open and the site has one login. Otherwise Sioul's window comes forward: the first time in a session, to open your vault (your master password, then a code from an app or by e-mail: Sioul cannot ask for a security key on Android); and the chooser, when the site has several logins or none, or when you asked **Choose a login…**. Once you choose, the site comes back, filled; **Cancel** brings it back with nothing filled. The window waits ten minutes for your choice; after that it closes its card and the site comes back with nothing filled, saying so. A login is filled only into the page you asked from: if the page moved to another site meanwhile, nothing is filled and Sioul says so.
- **Remove this site** also forgets its login on this device. Where the device's web view cannot clear everything for one site, a line says what stays and how to clear it.
- **In your browser, and why**: where the device's web view (Android's own engine for pages inside apps) is missing, older than version 120, or draws pages inside Sioul itself (where a page's crash would close Sioul), a site opens in your browser, as before, and its line says why. Settings ▸ Devices, this device's card, says the web view's version and what it cannot carry.

What Android does not give, whatever Sioul does:

- **A site's news** comes from its own app, or from Sioul on a computer. A site inside Sioul tells nothing while its screen is closed or behind another app, and this version gathers none of its notifications yet.
- **The camera, the microphone and your location** are refused; the menu above the site says that the site asked. Asking you, site by site, is not built.
- **No security key, no passkey** inside Sioul, and **no screen sharing** in a call: those go through **Open in the browser**, as does a site that refuses to open inside an app (Sioul tells sites honestly that it is one, without your device's model).
- **Silence its sounds** and calmer colours are a computer's; calls and darker pages inside a site are not built on a phone.

## Notifications at your pace

Every site's notifications are accepted, then kept by Sioul; the site itself never shows them.

- From the site in front of you: nothing more.
- From a chat in **Real time** (its box, in the row above it): a desktop notification at once, with the site's icon. A click on it opens the site at that conversation; the same conversation's next message takes its place; it goes after a few minutes, a call when the site ends it; every message stays on the Porch until you open its site, told or not ([What reaches you](notifications.md#to-know-or-to-do)). Every site's notifications come at once in the same way while you let everything through ([What reaches you](notifications.md#let-everything-through)).
- **A call** ("incoming call") comes at once, unless the site is silenced. A missed call waits like the rest.
- Everything else waits on [the Porch](porch.md#above-the-lanes), under **Sites**: one row per site, with its last lines and **Open**. Opening the site clears its news.

At set times (09:00, 13:00 and 18:00, unless you set others), one notification, "Your sites have news", gathers which sites have news since the last one, with **Open the Porch**: each news is named once, and waits on the Porch until you open its site. It names the sites of these hours whose sounds are not silenced. Three a day helped most in a field trial (Fitz et al. 2019).

The times are **Gathered at**, in Settings ▸ What reaches you ▸ Notifications on this computer ([The gathered times](notifications.md#the-gathered-times)). An exception for your sites' gathered notifications, **When you are awake**, brings each site's news as it comes, in those same hours; **Never** makes no gathered notification at all.

A site whose hours have not come keeps its notifications, real time and calls included, until they do.

A message from a site's domain ("you have a new message in your secure space") gets a button above it: **Open** the site.

## Calls

Chats, video calls and dating sites have the microphone and the camera. A call starts on the camera and the microphone chosen in **Devices for calls…**, and plays its sound through the speaker chosen, from a site's very first call.

While a site has a call, a camera button appears in the row above it, beside **Silence its sounds**. It opens the lists of cameras, microphones and speakers. A choice takes effect at once in every call open in Sioul, as soon as the new device has opened, without cutting the call, and it stays for the next calls. Calls in a pop-up window, or inside a frame of another site, change too. During a call, a device you choose in the site's own menu is kept for that call; that menu may still name the old device after a change in Sioul.

**The system's own** follows your system: on Linux, choosing another default microphone or speaker in your desktop's sound settings moves a call that uses the system's own at once. A call on a device you named, in Sioul or in the site, stays on it.

When a device cannot be opened, because another program holds it or it is unplugged, the line above the site says so, and the call keeps the device it had.

**Share in the call** lets you choose a whole screen, one window, or nothing. When a site asks for the microphone while it is off, the status line says so, with where to turn it on. The place where you are is never given to any site.

## Files a site offers {#downloads}

On a computer, when a site offers a file (a statement, an invoice, a form), a card opens over the site, or over the pop-up that offered it, and asks where the file goes. Meanwhile the file comes into Sioul's own private folder and waits there; it goes nowhere else before you say where, and **Cancel** deletes it.

- **The file**: its name, which you may change; its size when the site says it; the site it comes from. A program (an installer, a script) is said to be one, with a word of caution: keep it only if you trust the site. Sioul never starts one, and never files one in Notes, Papers, Letters or your invoices; a client's file takes it, as it takes any attachment.
- **Where**, one of seven, each saying where it goes or why it cannot take this file:
    - **Downloads**: your system's Downloads folder.
    - **A folder I choose…**: your system's "Save as" window, for the folder and the name.
    - **Notes**: the folder new notes go into, for what Notes show: pictures, PDFs, sounds, texts and office documents. The file shows in [Notes](notes.md#pictures-pdfs-and-sounds) and can be tied like any note.
    - **Papers**: the papers' folder, and a paper made at once, with a title and a type guessed from the file's name. While you are still on the Sites page, [its form](papers.md) opens to correct them; closing it keeps the paper.
    - **Letters**: where scans arrive, as a letter received; it is read within a minute where this computer reads scans. PDFs and pictures only.
    - **A client's file**: you choose the client, by a part of the name, then the folder when their file has some. Nobody is chosen for you; today's and tomorrow's clients come first in the list. The file joins [their attachments](client-files.md), sealed with the rest. **Undo** takes it out and asks again where it goes.
    - **An invoice**: a PDF, a picture or an electronic invoice, 16 MB at most, filed among [your invoices](time.md#invoices-from-elsewhere). Its card opens, to check what was read. **Undo** takes it out and asks again where it goes.
- **Save**, or **Cancel**: what came is deleted.

With the keyboard, the arrows move the choice among the places, and Enter on a place saves there.

The place you chose last for a site is offered first the next time: a bank's statements that always go to Papers take one press; for a client's file, you choose the client each time. Several files at once are asked one after the other; three of one site wait at most, and a site that keeps offering files can be refused as a whole, until you close or reload it. A file offered while you are on another page waits in Sites, and the status line says so.

While a file comes, the status line says so. Once it is there, one notification names it, with **Open** and **Show in its folder** for your system's folders; for Notes, Papers, Letters and your invoices, it opens it there, in Sioul. For a client's file, it names neither the file nor the client, and opens the client's page. A file that fails or is cut short gets a notification too, and nothing half-written is left anywhere. A place that cannot take a file once it came (a full disk, a folder closed) asks again where it goes. A name already there gets a number ("statement (2).pdf"): no file is ever replaced.

<!-- colour: the sites' colours (docs/colour.md). -->
## Colours {#colours}

A screen wider than sRGB, as many photo laptops and some monitors have, makes websites' colours louder than their makers meant: a green comes out more saturated, a red brighter. On a computer, Sioul shows every site in your screen's own colours, read from its colour profile, and can soften loud colours further.

- **Colours for this screen**, in this page's ⚙ (under the list of sites, after **Usual sites**): on unless you turn it off. On Linux with X11, Sioul converts sites to the profile your desktop publishes for each screen (with colord, `xiccd` or KDE's colour service), and follows a window moving to another screen. Under Wayland and on macOS, your desktop adapts colours itself, and Sioul leaves it to it, so that nothing is converted twice. The setting says which.
- **Calmer colours on sites**, under it: Off, A little, More, Black and white. Loud colours are softened, their lightness and hue kept; greys, soft tints and faces barely move. **Black and white** takes every colour away, lightness kept, on the sites, a bookmark's page and a message's HTML. It works on every computer, with or without a profile.
- Both change every open site at once, its pop-up windows too, without reloading anything. Sioul's own window around the sites keeps its colours.

## Security keys

When a site asks for your security key (a YubiKey or another FIDO2 key, to sign in to GitHub, Google or Proton), Sioul's own dialog names the site that asks, lets you choose among the key's accounts when it keeps several, asks for its PIN when it has one (or for a new one, when the key asks for it), says when to touch it, and says in plain words why it failed (not registered, PIN blocked, too late), with **Try again**. Passkeys kept on the key work. Passkeys kept in a phone or in the system do not, on Linux and macOS; on Windows, Windows' own dialog takes the key.

## Logins from Bitwarden

Sioul fills logins from your Bitwarden vault, read by Sioul itself: nothing else to install.

1. In Accounts ▸ Your accounts, at the top, under **Password manager** ([Accounts](accounts.md#your-password-manager)): your Bitwarden account's e-mail, and its server when it is not bitwarden.com (bitwarden.eu, or your own, Vaultwarden too), then **Add your Bitwarden account**. It is set once, for the whole app, on that card alone; a login asked here before then says so, with **Add your Bitwarden account**, which opens the card.
2. On a site's login page, **Fill the login** (on a phone, **Fill from Bitwarden** in the menu above the site: [On a phone or a tablet](#on-a-phone-or-a-tablet)).
3. The first time in a session, open the vault: with **your security key** alone (when Bitwarden knows it as a passkey used for encryption), or with your master password, then the second step your account asks for (a security key, an authenticator app's code, a code by e-mail, a YubiKey's code, a recovery code). Duo cannot be used here. The vault then stays open until you lock it, until it has gone unused as long as you chose, or until Sioul closes.
4. To lock it, in the same card: **Bitwarden on this device** says whether it is open, with **Lock**, or locked, with **Unlock**; **Lock Bitwarden** locks it after a time without use (opening it, a login looked for or filled), from five minutes to four hours, as Bitwarden's own apps do. Until you choose, it stays open until Sioul closes.

Sioul fills at once the login made for the very address in front of you (the same host, with or without "www."), when it is the site's only one, or the login you chose last on that address. When a site has several logins, or none, or its one login was made for another address of the same site, the list of your logins opens; once you choose there, that login is filled at once on that address next time. **Choose a login…**, in the open site's menu (⋮), opens the list any time. Its first line says which site the login will be filled in. A login made for another address is filled only when you choose it, and the list says which address it was made for, so that a look-alike site shows. Two fields find logins, each optional, both together when both are filled:

- **Site**: the site's domain to begin with, its own address first. Change it for a sign-in on another site (accounts.google.com, for a site that signs in with Google), or type words: "ameli" finds ameli.fr and assure.ameli.fr, not camelia.com; a login without a site is found by its name. Never by a user name: "gmail" finds Gmail's logins, not every login with a Gmail address.
- **User name**: any part of it, alone or with a site.

The login you chose last on a site comes first the next time, its domain in Site when it was made for another one. Tab goes from one field to the other, Enter takes the first login (or the one you moved to with the arrows), Escape closes.

For a mail account's password (**Password…** ▸ **From Bitwarden…**, on the Accounts page), User name holds the name the account logs in with (its address, most often) and Site starts empty: a mail server's address (imap.gmail.com) is seldom the one where your provider's login is kept (accounts.google.com). The logins made for the address's own domain are listed too, whatever their user name: your provider's login kept under a customer number or another address is found all the same, after the logins whose user name is the address. A phone takes passwords this way too; its vault opens with your master password and a code, since Sioul cannot ask for a security key on Android ([Accounts](accounts.md#your-password-manager)).

On a page asking for a one-time code, **Fill the login** writes the code your vault's secret gives now.

Your master password and keys are never kept. The logins stay in memory while the vault is open, and leave it when it locks. Nothing is ever written to your vault.

## Where it is kept

Each site's address and choices are in Sioul's settings. The sites' cookies and files live in one browser profile of Sioul's own, apart from your usual browser. Their notifications wait in Sioul's state folder until you look.

When Sioul closes, it closes each site as a browser closes its tabs: a site that keeps your login in the open page, as Discord does, finds it the next time.

## With an AI agent {#with-an-ai-agent}

An agent you connect ([Using an AI agent](ai-agent.md)) reads the list of your sites and their settings while **Sites** is on **Read** in **Settings ▸ AI agents**. It never sees a site's page, its cookies, nor your logins.

On **Read and write**, and when you ask, it adds a site or changes its settings, with **Undo** in the window.

## Going further {#going-further}

- **What a site is for** (⋮ ▸ **For**: work, your admin, leisure, or several) decides the hours in which it comes forward ([Hours](hours.md)). Unsaid, it follows its type: secure mailboxes are your admin; chats, social networks and dating are leisure.
- **People you listed**: when a chat's notification names someone your contacts know, that person's row in [What reaches you](notifications.md#by-person) may hold it longer, never shorter: a blocked person's chat notifications never come.
- **A limit a day on chats**, on the [Health](health.md#chats) page: once the minutes you chose are used, the chats are covered and silent for the time you chose.
- **Link to…** ties a site to a task, a note, a contact or a project; the link opens the site.
- **Pop-ups**, such as a sign-in window or a call's window, open in a window of their own, with the rights of the site that opened them.
- **One profile for every site**: each site keeps its own login, but two accounts of the same service (two WhatsApp numbers) cannot be open side by side.
- **Your pinned sites travel with your settings**, each site apart: two sites pinned on two devices at the same moment both stay. While one of your devices still runs an older Sioul, they travel as one list, and only the later list is kept ([Devices on different versions of Sioul](sharing.md#devices-on-different-versions)).
- **Your own list of usual sites**: the list is a plain file (`sites.json`) that anyone can correct without building Sioul; a copy in `~/.local/share/sioul/presets/` is used when it is newer than Sioul's own. See [the developers' notes](../dev/sites.md#presets).
- **Limits**: signing in with Google inside a site may be refused, since Google blocks sign-ins in browsers it takes for embedded ones; a call cannot go full screen. What was tried, and with which sites: [Works with](compatibility.md#sites).

## Why it works this way {#why-it-works-this-way}

Offices that moved their mail to their own sites moved the work of following it onto people: a personal space not read in time can cost a person their rights (Défenseur des droits 2022), and remembering passwords and copying codes are "a very high or impossible burden" for some people (WCAG 2.2, SC 3.3.8). So each site is logged in once, Bitwarden fills its login when you ask, and its news waits for your hours, said in one line on the Porch.

More in [what the research says](../dev/research.md), finding 37.

## Compared with other apps {#compared-with-other-apps}

**Notifications for your hours, and the offices ready to pin.** Apps that keep web services in one window, and a browser with containers, compared. No other app's documentation describes holding notifications until your hours and giving them together at set times: Ferdium and Rambox mute them on a schedule, Wavebox for a set time. Sioul has the secure spaces of banks, insurers and public offices ready to pin for France, Canada and the United States; it fills Bitwarden logins with nothing to install; its own dialog asks a security key's PIN on Linux, where Electron, which Ferdium and Rambox are built on, turns such a request down; and it keeps your sites in step between your computers without an account at a company. Others do more elsewhere: they open two accounts of one service side by side, take browser extensions and ad blockers, and on Android Sioul shows your sites without their notifications.

As of October 2026, from each app's own documentation.

✓ documented; **partly**, with a note; ✗ not found in the app's own documentation (for Sioul: not built); ? not confirmed; — not applicable. Sioul's column was checked against its code.

=== "Everyday"

    | | Sioul | Ferdium | Rambox | Shift | Wavebox | Firefox + containers |
    |---|---|---|---|---|---|---|
    | Notifications kept for your hours, then given together at set times | ✓ | partly¹ | partly² | ✗³ | partly⁴ | ? |
    | Banks', insurers' and public offices' secure spaces, ready to pin | ✓⁵ | ✗⁶ | ✗⁶ | ? | ? | — |
    | A ready-made list of services to pin | ✓⁷ | ✓⁷ | ✓⁷ | ✓⁷ | ✓⁷ | — |
    | Microphone, camera and screen sharing allowed site by site | ✓ | partly⁸ | partly⁸ | ✓ | ✓⁹ | ✓ |
    | Two accounts of one service, side by side | ✗¹⁰ | ✓ | ✓¹¹ | ✓ | ✓ | ✓ |
    | Browser extensions, ad blocking | ✗ | ✗ | ✓¹¹ | ✓ | ✓¹² | ✓ |
    | On Android | partly¹³ | ✗ | ✗ | ✗ | ✗ | partly¹⁴ |

    1. A do-not-disturb window each day, from one time to another; no gathering at set times.
    2. Work hours for each workspace, outside which its notifications are muted, and a Focus Mode; no gathering at set times.
    3. Notifications allowed or blocked app by app.
    4. A Focus Mode for a set time, by group of apps.
    5. For France, Canada (with Québec) and the United States; elsewhere, add yours by hand.
    6. None among its ready-made services; any site can be added by hand.
    7. Sioul about 400; Ferdium 441 and Rambox 782, counted in their lists; Wavebox over 2,500 and Shift 4,500, as they say.
    8. Notifications and sound service by service, but no setting for the camera or the microphone service by service (Rambox has them allowed for the whole app, in the system's settings).
    9. The camera and the microphone, site by site.
    10. One browser profile holds every site: each keeps its own login, but not two accounts of the same service.
    11. With the Pro plan.
    12. Any Chrome extension; no ad blocker of its own.
    13. Your sites, added and changed there, open inside Sioul where the device's web view can carry them, else in its browser; without their notifications, a security key, the camera or the microphone yet.
    14. Firefox runs on Android and iOS; its containers do not.

=== "Technical"

    | | Sioul | Ferdium | Rambox | Shift | Wavebox | Firefox + containers |
    |---|---|---|---|---|---|---|
    | A security key (FIDO2) with its PIN, inside sites | ✓¹ | partly² | partly³ | partly⁴ | ✓⁵ | ✓⁶ |
    | Logins filled from Bitwarden | ✓⁷ | ✗⁸ | ✓⁹ | ✓¹⁰ | ✓¹⁰ | ✓¹⁰ |
    | Your sites on your other computers, without an account at a company | ✓¹¹ | ✓¹² | ✗¹³ | ✗¹³ | ✗¹³ | ✗¹⁴ |
    | Free software | ✓ GPL-3.0+ | ✓ Apache-2.0 | ✗ | ✗ | ✗ | ✓ MPL-2.0 |

    1. Sioul's own dialog on Linux and macOS, with the key's PIN; on Windows, Windows' own dialog. Expected with GitHub, Google, Proton and Bitwarden ([Works with](compatibility.md#sites)).
    2. Electron, which Ferdium is built on, turns down a request when the key asks for its PIN. Ferdium added another library for passkeys on Linux in version 7.2.0; an open report says a FIDO2 key does not sign in to Microsoft Teams there.
    3. Its help says security keys work on Windows, not fully on macOS and some Linux systems.
    4. For single sign-on, on Windows only; described as not working as a second step.
    5. "Exactly as in any other browser"; the key's PIN is not mentioned.
    6. USB FIDO2 keys on macOS and Linux since Firefox 114, with their PIN.
    7. Read by Sioul itself, nothing to install, never written to; the vault also opens with your security key alone.
    8. Its maintainers declined it as out of scope.
    9. Through Bitwarden's extension, with the Pro plan.
    10. Through Bitwarden's extension.
    11. Sealed, through a folder that your own sync app carries.
    12. With Ferdium's server, run by yourself.
    13. With an account at Rambox, Shift or Wavebox.
    14. With a Mozilla account.

**Other apps.** Franz (Windows, macOS, Linux) works as Ferdium and Rambox do: each service in a container of its own, about 75 ready-made services, 1Password filling with its Pro plan, a switch that mutes every service, and no hours for notifications. Station no longer has a product site; its last stable release dates from 1 December 2024. Choosing the camera, the microphone and the speaker for calls, and changing them during a call, which Sioul does, is left out of the tables: the other apps' documentation does not say how they do it.

??? info "Sources"
    - Ferdium: its home page, <https://ferdium.org/>, read 8 October 2026.
    - Ferdium: questions and answers, <https://ferdium.org/faq>, read 8 October 2026.
    - Ferdium: its interface's English strings (version 7.2.3), <https://github.com/ferdium/ferdium-app/blob/develop/src/i18n/locales/en-US.json>, read 8 October 2026.
    - Ferdium: its ready-made services (recipes), <https://github.com/ferdium/ferdium-recipes/tree/main/recipes>, read 8 October 2026.
    - Ferdium: release 7.2.0, <https://github.com/ferdium/ferdium-app/releases/tag/v7.2.0>, read 8 October 2026.
    - Ferdium: issue 2539, a FIDO2 key and Microsoft Teams on Linux, <https://github.com/ferdium/ferdium-app/issues/2539>, read 8 October 2026.
    - Ferdium: issue 1468, Bitwarden, declined as out of scope, <https://github.com/ferdium/ferdium-app/issues/1468>, read 8 October 2026.
    - Ferdium: issue 135, browser extensions, <https://github.com/ferdium/ferdium-app/issues/135>, read 8 October 2026.
    - Ferdium: its server, <https://github.com/ferdium/ferdium-server>, read 8 October 2026.
    - Ferdium: its code and licence, <https://github.com/ferdium/ferdium-app>, read 8 October 2026.
    - Electron: pull request 54355, a WebAuthn request cancelled when the key asks for its PIN (merged 25 September 2026), <https://github.com/electron/electron/pull/54355>, read 8 October 2026.
    - Rambox: features, <https://rambox.app/features/>, read 8 October 2026.
    - Rambox: prices, <https://rambox.app/pricing/>, read 8 October 2026.
    - Rambox: its list of apps, <https://rambox.app/apps/>, read 8 October 2026.
    - Rambox help: profiles and sessions, <https://support.rambox.app/support/solutions/articles/42000094794-profiles-session-management>, read 8 October 2026.
    - Rambox help: workspaces, <https://support.rambox.app/support/solutions/articles/42000027659-how-to-create-and-configure-workspaces->, read 8 October 2026.
    - Rambox help: Focus Mode, <https://support.rambox.app/support/solutions/articles/42000027999-focus-mode>, read 8 October 2026.
    - Rambox help: passkeys and two-factor authentication, <https://support.rambox.app/support/solutions/articles/42000110024-passkeys-and-two-factor-authentication-2fa-doesn-t-work->, read 8 October 2026.
    - Rambox help: extensions, <https://support.rambox.app/support/solutions/articles/42000092789-extensions-how-to-add-and-configure-them>, read 8 October 2026.
    - Rambox help: sharing your camera, microphone or screen, <https://support.rambox.app/support/solutions/articles/42000093043-issues-sharing-your-camera-microphone-or-screen->, read 8 October 2026.
    - Rambox: questions and answers, <https://rambox.app/faqs/>, read 8 October 2026.
    - Rambox help: how Rambox works, <https://support.rambox.app/support/solutions/articles/42000081279-how-does-rambox-work->, read 8 October 2026.
    - Rambox: its licence agreement, <https://rambox.app/eula/>, read 8 October 2026.
    - Shift help: cookies and partitions, <https://support.shift.com/hc/en-us/articles/39174004970004-How-Cookies-and-Partitions-are-Handled-in-Shift>, read 8 October 2026.
    - Shift help: several accounts, <https://support.shift.com/hc/en-us/articles/39236976528916-How-to-Log-Into-Multiple-Accounts-in-Shift>, read 8 October 2026.
    - Shift: its apps, <https://shift.com/apps/>, read 8 October 2026.
    - Shift help: notifications, <https://support.shift.com/hc/en-us/articles/39195849411220-Managing-notifications-in-Shift-Browser>, read 8 October 2026.
    - Shift help: two-factor authentication and single sign-on, <https://support.shift.com/hc/en-us/articles/39170248336020-Using-2FA-and-SSO-in-Shift>, read 8 October 2026.
    - Shift help: extensions, <https://support.shift.com/hc/en-us/articles/28587706143252-How-to-add-extensions-in-Shift>, read 8 October 2026.
    - Shift help: the Blocker add-on, <https://support.shift.com/hc/en-us/articles/45561439081748-All-about-Shift-Browser-s-Blocker-Add-on>, read 8 October 2026.
    - Shift help: camera, microphone and screen-sharing permissions, <https://support.shift.com/hc/en-us/articles/39167776055316-How-to-Fix-Camera-Microphone-and-Screen-Sharing-Permissions>, read 8 October 2026.
    - Shift help: sync settings, <https://support.shift.com/hc/en-us/articles/35017689014676-How-to-manage-your-Sync-settings-in-Shift-Browser>, read 8 October 2026.
    - Shift help: on a phone or a tablet, <https://support.shift.com/hc/en-us/articles/38736611711380-Is-Shift-available-on-mobile-or-tablet>, read 8 October 2026.
    - Shift: prices, <https://shift.com/pricing/>, read 8 October 2026.
    - Wavebox: features, <https://wavebox.io/features>, read 8 October 2026.
    - Wavebox: prices, <https://wavebox.io/pricing>, read 8 October 2026.
    - Wavebox hub: Focus Mode, <https://hub.wavebox.io/focus-mode/>, read 8 October 2026.
    - Wavebox hub: passkeys, <https://hub.wavebox.io/passkeys/>, read 8 October 2026.
    - Wavebox hub: password managers, <https://hub.wavebox.io/password-manager/>, read 8 October 2026.
    - Wavebox hub: microphone and camera permissions, <https://hub.wavebox.io/microphone-camera-permissions/>, read 8 October 2026.
    - Wavebox hub: profile sync, <https://hub.wavebox.io/profile-sync/>, read 8 October 2026.
    - Wavebox hub: ad blocker, <https://hub.wavebox.io/ad-blocker/>, read 8 October 2026.
    - Wavebox: download, <https://wavebox.io/download>, read 8 October 2026.
    - Wavebox: its earlier repository, without a licence file, <https://github.com/wavebox/waveboxapp>, read 8 October 2026.
    - Firefox Multi-Account Containers: its add-on page, <https://addons.mozilla.org/en-US/firefox/addon/multi-account-containers/>, read 8 October 2026.
    - Firefox Multi-Account Containers: its details through the add-ons API, <https://addons.mozilla.org/api/v5/addons/addon/multi-account-containers/>, read 8 October 2026.
    - Firefox: enterprise policies, permissions, <https://github.com/mozilla/policy-templates/blob/master/docs/index.md>, read 8 October 2026.
    - Firefox 114: release notes (FIDO2 keys over USB), <https://www.firefox.com/en-US/firefox/114.0/releasenotes/>, read 8 October 2026.
    - Bitwarden for Firefox: its add-on page, <https://addons.mozilla.org/en-US/firefox/addon/bitwarden-password-manager/>, read 8 October 2026.
    - Firefox Multi-Account Containers: its English strings, <https://github.com/mozilla-l10n/multi-account-containers-l10n/blob/main/en/messages.json>, read 8 October 2026.
    - Firefox: on Android and iOS, <https://www.mozilla.org/en-US/firefox/browsers/mobile/>, read 8 October 2026.
    - Mozilla: licensing, <https://www.mozilla.org/en-US/foundation/licensing/>, read 8 October 2026.
    - Firefox: features, <https://www.mozilla.org/en-US/firefox/features/>, read 8 October 2026.
    - Franz: its home page, <https://meetfranz.com/>, read 8 October 2026.
    - Franz: prices, <https://meetfranz.com/pricing>, read 8 October 2026.
    - Franz: features, <https://meetfranz.com/features>, read 8 October 2026.
    - Franz: its repository (Franz 5), <https://github.com/meetfranz/franz>, read 8 October 2026.
    - Station: its releases, <https://github.com/getstation/desktop-app/releases>, read 8 October 2026.
    - Station: its repository, <https://github.com/getstation/desktop-app>, read 8 October 2026.

## For technical readers {#for-technical-readers}

- **The browser**: Qt WebEngine (Chromium). Every site lives in one persistent profile of Sioul's own, `sioul-sites`, apart from your usual browser: its cookies kept, a disk cache of 512 MB at most, its permissions stored. Sioul sets no cookie filter of its own. The user agent and the client hints leave out Qt's name, since some chats and Google's sign-in refuse browsers they take for embedded ones.
- **Permissions**: notifications are granted to every site and caught by Sioul; the clipboard, read and write, is granted unless the site's ⋮ ▸ **Reading the clipboard** is off (on at first), since Qt WebEngine asks one permission for both: off, the site can neither read what you copied elsewhere nor copy from its page; on a computer, ⋮ ▸ **Let it go after an hour hidden, to save memory** (off at first; not offered for a site kept open to hear from it) frees a site's page once it has been hidden an hour, and it loads again when you open it, perhaps asking you to sign in again; the microphone, the camera and screen capture follow the site's switches, and a request while they are off is refused and said in the status line; everything else (location, the computer's fonts, the pointer lock) is refused.
- **Addresses**: a site is pinned only at an `https://` address: Sioul refuses any other, since a site's sign-in should never travel in clear.
- **Security keys**: WebAuthn through Qt WebEngine's own request (Chromium's FIDO code, over USB HID). On Linux it works with Qt WebEngine built with udev and systemd's rules for keys, with no rule to add; the Flatpak needs `--device=all`. A one-line script takes `PublicKeyCredential.getClientCapabilities()` away from every page, since Qt 6.10 and 6.11 never answer it (QTBUG-149575) and sites would wait forever. On Windows, Windows' own dialog handles the key.
- **Colours**: each site's picture goes through a shader that looks every pixel up in a table made for the screen: 33 × 33 × 33 entries of the screen's linear values, then its tone curve in 1,024 entries, in half floats, made with Little CMS from the screen's ICC profile (the X11 `_ICC_PROFILE` atoms, matched to screens through colord); calmer colours limit chroma softly in OKLCh before that. Within one 8-bit code of Little CMS's own transform. Details: [colour.md](https://sioul.aurelienpierre.com/dev/colour.html).
- **Devices for calls**: a script runs in every page and frame of a site. For each call, it gives the page a relay track for its camera and one for its microphone (Chromium's `MediaStreamTrackGenerator`, fed from the real device through a `MediaStreamTrackProcessor`). A change replaces what feeds the relay, never the call's own tracks, so the site's mute button, its voice meter, its effects and hanging up keep working. Devices are asked for by their names, since the browser's ids are each site's own. Before a site was first allowed a device, its names are unknown: the call is moved to the chosen device right after that first grant, before the page sees it. The speaker is given, with `setSinkId`, to every element and audio context the page plays through. A site allowed no microphone and no camera never receives the names. It is checked with Chromium's fake devices, in a sandbox where no real camera or microphone can be opened.
- **Downloads**: each request of Qt WebEngine is accepted at once into a folder of its own in Sioul's cache (`~/.cache/sioul/downloads/`, yours alone), under its name made one plain file name: no separator, no "..", no leading dot, no character a file system refuses, no mark that turns text right to left, no invisible filler, 120 characters at most, its extension kept (and a type's when it had none). It waits there for your answer, never longer than its bounds (three per site, 1 GB, 200 MB left free), and the whole folder is emptied when Sioul starts; quitting cancels what still comes. The browser engine itself starts every download as a hidden file in your Downloads folder for an instant (milliseconds; up to half a second when a large file comes from the same machine), then hands it over: Sioul cannot prevent that, and never sweeps that folder, since other browsers name their hidden files the same way; after a crash or a power cut in that instant, such a hidden file may stay there. Placed, a file is checked by your antivirus when there is one, written beside its place under a hidden name, synced, then given its name by a link that fails when the name is taken (or created new where links are not made), so that no file is ever replaced; it gets the mark your system gives files from the Internet. When there is no antivirus, or the file is larger than it scans, the status line and the notification say that it was not checked, and why. Papers and Letters take it through their own ways in. A request's page is read once, when it is offered. The place chosen last for each site is kept on this computer, in `~/.local/state/sioul/downloads.toml`. Your system's own "Save as" window may ask "Replace?" by itself: Sioul gives the name a number all the same.
- **Icons**: the site's own `<link rel="icon">`, the largest, else `/favicon.ico`, over HTTPS only, redirects included; kept a week in `~/.cache/sioul/favicons/`.
- **Notifications**: kept in `~/.local/state/sioul/site-notices.toml`, the newest 200, 300 characters each; what reaches you and when follows [What reaches you, and when](notifications.md).
- **Bitwarden, as Bitwarden's own clients do it**: the master key is made from your master password by PBKDF2-SHA256 or Argon2id, as your account says, with the server's settings held to Bitwarden's own bounds (PBKDF2, 5,000 to 2,000,000 iterations; Argon2id, at least 2 passes, 16 to 1,024 MiB, 1 to 16 lanes), so that a server cannot make your password cheaper to guess. The login sends a hash of it, never the password. The user key is opened through HKDF-stretched keys; each AES-256-CBC item is checked by its HMAC-SHA256 before anything is decrypted, and newer accounts' items are read too (COSE: XChaCha20-Poly1305, AES-256-GCM); an organisation's key comes through your RSA key (RSA-OAEP).
- **Your security key alone** opens the vault through WebAuthn's PRF extension, salted as Bitwarden's apps salt it, which opens the key Bitwarden keeps for that passkey; a passkey of another Bitwarden account is refused. As a second step, the key answers Bitwarden's own security-key page, held unseen in the dialog, since a key signs only for the vault's own address. One-time codes follow RFC 6238 (SHA-1, SHA-256, SHA-512, and Steam's five characters).
- **What reaches Bitwarden**: HTTPS only, and only the server's version, the prelogin, the login, the passkey options, the e-mail code when you choose that step, and the vault itself (`/sync`). Nothing writes to the vault. The master password and the keys live in memory and are wiped once dropped; the keyring keeps only the "remember this device" token; the login chosen last for each site is kept by its item's id, with no secret.
- **Filling**: the login travels as data into a short script, never as code, and is written into the page's password field and the name field before it, as typing would, or into the one-time code's field. A login is filled at once only when it is the site's one login and is made for the page's own address (its host and port, with or without "www."), or when you chose it there last. The page itself checks its own address before anything is written, so a page that moved to another site meanwhile gets nothing.
