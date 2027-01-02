---
description: The Accounts page in Sioul - one card per address, a switch for each of its services; Google signed in on Google's page; passwords in your system's keyring, or from Bitwarden; your OpenPGP keys, on this device or on a security key; compared with other mail apps.
---

# Accounts

## In short {#in-short}

**Accounts** is the person icon at the bottom of the left column. It holds one card per address, with a switch for each of its services: mail, calendars and contacts, Google's. Passwords go to your system's keyring and never travel between your devices; Google is signed in on Google's own page; Bitwarden can give an account its password. The **Encryption** tab holds your OpenPGP keys, kept on this device or on a security key such as a YubiKey.

Who may reach you, and when, is in Settings ▸ [What reaches you](notifications.md). Sites (secure mailboxes, chats) are not accounts: they are made and changed on the [Sites](sites.md) page.

## Protected by default {#what-is-protected}

- Every password goes to your system's keyring, never into a file. Passwords never travel between your devices: each device asks once.
- Sioul talks to your mail, calendar and contacts servers over encrypted connections only: there is no setting that turns this off.
- Google: you sign in on Google's own page, in your usual browser, with whatever Google asks there (your password, your security key, a passkey). Sioul never sees your Google password, and removing the account gives the access back to Google.
- Bitwarden can give an account its password: Sioul reads your vault itself and never writes to it.
- Your OpenPGP keys stay on this device, or on your security key; those you write to receive your public key with your messages, so that they can answer encrypted.
- On a security key, your keys never leave it. Its PIN is kept in memory a quarter of an hour without use on a computer, typed for each use on Android, and never written anywhere.
- Looking up someone's key tells a server whose key you look for: Sioul does it only when you ask.

## Your accounts

<figure markdown="span">
  [![The Accounts page on its tab "Your accounts", beside Add an account and Encryption: at the top, the "Password manager" card, with one line, the e-mail and server fields and "Add your Bitwarden account"; then "How far back mail and the agenda reach", set to 2 weeks, and "Fetch every", 5 min; below, the card of noa@example.com: "What this server offers" at its top, its mail service, "imap.example.invalid, port 993, encrypted from the start (TLS)", with a switch and Remove, then Password… and "Settings for this address", folded, its priority below, cut by the picture's edge.](../assets/screens/accounts.png){ loading=lazy }](../assets/screens/accounts.png "Open the picture at full size")
  <figcaption>One card per address, each of its services with a switch.</figcaption>
</figure>

**Your accounts** is the tab the page opens on. At the top, **Password manager**: your Bitwarden account, one for the whole app ([below](#your-password-manager)).

Then **How far back mail and the agenda reach**: from one week to one year, or everything. Older mail is fetched at the next round; "Everything" can take a while, and room on disk.

Then **Fetch every**: how often the folders other than the inbox are fetched, for every address whose card says nothing else, from 1 to 240 minutes, 5 unless you change it. The inbox comes as soon as the server says something arrived.

Then one card per address, with each of its services: **Mail**; **Calendars, tasks and contacts**; **Google: calendars, contacts and tasks**. Each has:

- **a switch**: off, the service keeps its settings and is neither synced nor shown;
- its server, and what its last fetch said, in a sentence;
- **Remove**.

An account that needs you (a password to give again, a sign-in refused, a problem that lasts) puts a dot on **Accounts**, and its card says why. Being offline for a while puts none.

**What this server offers**, at the top of the card, asks the server what else it has: calendars and contacts beside the mail, and for a Nextcloud, its version and its apps, each said to be in Sioul or not yet (they are listed once its calendars are here: their password asks for them). What Sioul can use is added from there: the mail in one click, with the password of its calendars, or with another password; calendars and contacts with **Add them**, which opens their form in [Add an account](#add-an-account), the address filled, for their password.

### Your password manager {#your-password-manager}

Sioul fills sites' logins and accounts' passwords from your Bitwarden vault, read by Sioul itself: nothing else to install. Its card, at the top of **Your accounts**, holds:

- **Bitwarden account**: its e-mail; **Bitwarden server**: empty for bitwarden.com, or bitwarden.eu, or your own server's address (Vaultwarden too).
- **Bitwarden on this device**: "Bitwarden is open." with **Lock**, or "Bitwarden is locked." with **Unlock**. Unlock opens the vault for the session: with your security key alone, or with your master password and the second step your account asks for ([Sites](sites.md#logins-from-bitwarden) says each). On a phone, by the master password and a code: an authenticator app's, an e-mail's, a YubiKey's, a recovery code.
- **Lock Bitwarden**: after a time without use, from five minutes to four hours, as Bitwarden's own apps do; until you choose, it stays open until Sioul closes.

Without an account, the card asks for it itself: one line, your Bitwarden account's e-mail, its server when it is not bitwarden.com, and **Add your Bitwarden account**, which opens the vault at once. It is set and changed on this card alone. The account travels with your settings to your other devices, when you [share them](sharing.md); the vault itself never leaves the device that opened it. On a computer, the Sites page fills logins from the same vault (a login asked before an account is set says so, with a button to this card); on Android, where sites open in the browser, the vault serves the accounts' passwords alone.

### A mail address

On its card, **Settings for this address**, folded until you open it:

- **What this address is for**: work, your admin, leisure, any of them together. Its mail is told in the hours for what it is for; your safe senders' shows on the Porch at their times and is told when those hours begin, and your Always through people's comes at once. Nothing ticked counts as work, so that the others' mail never reaches your evenings; your safe senders' is still told at their times. See [Hours](hours.md).
- **How far back**: how many weeks of this address's mail its folders show, or like the other addresses.
- **Fetch every**: how often its folders other than the inbox are fetched; 0 follows the other addresses, whose rhythm is **Fetch every** at the top of Your accounts. A public address can be fetched twice a day (720 minutes).
- **Protected against harassment**, and once it is on, **Let the AI read it first** (not offered for a work or school Microsoft address: its card says why). See [the Porch](porch.md#a-public-address-protected).

Always in view below it:

- **Priority**: *More important*, *Normal* or *Less important*. See [the Porch](porch.md#some-addresses-first-others-last).
- **Name and signature…**: your name, as recipients see it, and [your signature](#your-signature).
- **Its colour**, once you have more than one address: one of eight for the square that marks its mail in [All addresses](mail.md#all-addresses), or **As its rank gives it**. Your other devices draw the same.

Then **Server and folders**, folded: the server, the name under which your provider records its checks of senders (**Sender checks**, learned from your mail), and where its mail is kept on this device.

Below the cards, once an address lets the AI read it first, **Key for Anthropic's API** takes the key for Anthropic's service, used only by such addresses: paste it and choose **Keep**. It is kept in your system's keyring, never in a file; **Forget the key** removes it.

### Your signature {#your-signature}

**Name and signature…**, on an address's card, holds what goes below everything you write from it. Its words are in Markdown, with [their formatting](notes.md#formatting-a-text) above them. **Photo, logo and links** unfolds the rest, and the preview below shows the signature as it leaves:

- **Photo** goes beside the words, **Logo** below them: a PNG, JPEG, WebP or GIF picture under 20 MB. Sioul makes it small, and writes it again without what a camera adds to it: the place, the date, the device.
- **Links** have words and an address: a web page, an e-mail address or a phone number. Words left empty are the site's name.
- **Pictures in replies too**: unless you tick it, your photo and logo go with new messages and forwards only, and your answers stay light.

The pictures travel inside the message: nothing is fetched when someone reads it, and nobody learns when they did. Your other devices get the same signature; update Sioul on all of them, since an older version sends without it.

A message of a few words with pictures can look like advertising to some spam filters. For a first message to someone, a line or two more helps.

### Refresh everything {#refresh-everything}

**Refresh everything**, at the foot of the places (++f5++), asks every server at once, on a computer as on a phone: the mail and drafts of your addresses, your agendas, tasks and contacts, the notes, papers and letters kept as files on your server, the calendars you read by their address, what your devices share, and your extensions. What was refused or failed before, and waited for its next try, goes with it.

The button turns until all have answered, two minutes at most; what is still going on then is named, and goes on by itself. At the end, the status line says what was left out: an item its server refused again, a calendar that could not be read, an extension you are not signed in to on this device.

Two things stay as they are: an item you keep on this device only, and a server that asked Sioul to come back later, which is asked again at the time it gave.

### What did not reach its server {#what-did-not-reach-its-server}

An item that its server refused, or has not taken yet, stays on your device and is listed, one line per item: events, tasks and contacts of a calendars-and-contacts account, and notes, papers and letters kept as files on your server. On the account's card, a quiet line says **Some items have not reached this server yet**, with **What did not reach its server…**. In Agenda ⚙, the **Synced** of the list or agenda that holds such an item leads to its lines, and the item's own card says **Not on its server yet · Why**.

Each line opens a card that says what happened (what Sioul tried, the server's answer in plain words, its status in small print, when it was first refused, last tried and how often), the likely cause, and the ways out that apply, each in one sentence:

- **Try again now.**
- **Send it as a new item**: a fresh address, and a fresh identity when the server may still hold the old one (Nextcloud keeps a deleted item in its trash bin for 30 days).
- **Move it** into another agenda or list of yours.
- **Keep it on this device only**: Sioul stops sending it; it stays, marked.
- **Take the server's version**, or **Keep mine and send it again**, when the server holds another version.
- **Open it**, and **Remove it here**, for a new item its server never had: this device only.

Each way taken is said on the status line, with **Undo** where it applies. An item refused the same way three times is tried again less often, from an hour up to once a day, and its line says when; it is never dropped. **Refresh everything** tries them all at once, and so does each new version of Sioul, once, since it may send what the one before could not. A line leaves by itself once its item reaches its server. The list is this device's own: each of your devices sends its own changes.

### Removing one

**Remove** asks first. A mail account's password leaves the keyring; its mail stays on your disk and on the server. For Google, the access is given back to Google: the mail's and the calendars' apart, so that removing one leaves the other its access. For Microsoft, its sign-in is forgotten on this device, and **Remove** also asks whether to delete the mail Sioul keeps on this device for that account: yes, unless you untick it. Microsoft offers apps no way to give an access back: the line Sioul then shows names Microsoft's page where you withdraw it.

### An account from your other device

[Sharing between your devices](sharing.md) brings your accounts, never their passwords. Such an account says it has no password here yet, with **Password…** on its card: type it, or choose **From Bitwarden…** (shown once your [password manager](#your-password-manager) is set). The logins whose user name is this address are listed, then those made for its domain under another user name (a customer number, another address), the server's own first; choose one, or type a site to narrow them ([Sites](sites.md#logins-from-bitwarden)). When the password would go to a server it was never given for on this device, the dialog names that server before you keep it. The password is tried with the server, then kept in this device's keyring, and the account syncs again at once. Every account that signs in with a password keeps **Password…** on its card, whatever its line says, so you can always give it again. When a server of the account refused the one kept, by its sync or while sending, the button stands out, and a line says so if the account's own line does not. At Yahoo and Gmail it reads **App password…**, with **Make an app password** beside it, which opens the provider's page. Sioul sends a refused password no more by itself until you give it again.

**Servers…**, beside **Password…**, corrects a mail account's servers, their ports or its login without removing it ([First steps](first-steps.md#correct-servers)).

From this page, your Bitwarden vault opens as from the Sites page: with your security key, alone or as a second step, or with your master password and an app's code, an e-mail's, a YubiKey's code, a recovery code. It then stays open for every page until you lock it, until the time without use chosen under **Lock Bitwarden** has passed, or until Sioul closes. On Android, a security key cannot open the vault yet: use another second step of your Bitwarden account.

### Google's mail

Gmail or Google Workspace mail signed in with Google says when Google ends the access (your Google password changed, your own Google app deleted, a Google project left in testing). On its card, **Sign in again** opens the mail form in [Add an account](#add-an-account), its address filled: **Sign in with Google** there opens Google's page again, in your browser; **App password…** gives it an app password instead. Google's calendars, contacts and tasks have **Sign in again** too when Google ended their access: it opens Google's page at once. Sioul never asks for your Google account's password. See [The window and signing in](first-steps.md#gmail-and-google-workspace).

### Microsoft's mail {#microsofts-mail}

Outlook.com, Hotmail, Live, MSN and Microsoft 365 mail signed in with Microsoft says when Microsoft ends the access (your password changed, ninety days unused, your organisation's rules), or when the mailbox stays closed to mail programs, with what to do. On its card, **Sign in again** opens the mail form in [Add an account](#add-an-account), its address filled: **Sign in with Microsoft** there opens Microsoft's page again, in your browser. An address added before with a password, at Microsoft's server, shows **Sign in with Microsoft** instead of **Password…**, which leads to the same form: Microsoft takes no password any more, app passwords included, and signing in forgets the one kept. Sioul never asks for your Microsoft password. Under **Server and folders**, its card says **Signs in**: with Microsoft, as a personal account or as a work or school one. See [The window and signing in](first-steps.md#outlook-and-microsoft-365).

## Add an account

The **Add an account** tab holds three forms, one after the other (once an account is added, the page returns to **Your accounts**):

- **Add a mail account**: your address, **Find the server**, your password, **Connect and add**. For Gmail and Google Workspace, **Use an app password** or **Sign in with Google** instead of a password (for Workspace, the sign-in is the dependable way: Google may not offer it an app password); for Yahoo Mail, an app password as the password (**Make an app password** opens your Yahoo account's security page); for Outlook.com, Hotmail, Live, MSN and Microsoft 365, **Sign in with Microsoft**. When nothing is found for a work or school address kept at Microsoft 365, **This address is at Microsoft**, under the form, brings Microsoft's sign-in. For a domain of your own kept at a host, Sioul looks for the host's server; when it finds none, the form opens empty for the server name your host gives, and **Sending server, when it cannot be found** takes another server for sending ([Your own domain at a host](first-steps.md#your-own-domain-at-a-host)).
- **Add contacts and calendars**: from a CalDAV and CardDAV server, such as Nextcloud, Fastmail, iCloud or your host: your address, its password, **Connect and add**; **Server address, when it cannot be found**, folded, takes the server's address and its login. Its address books and its calendars are then managed where they are used: Contacts ⚙ ▸ **Address books** ([Contacts](contacts.md#address-books)) and Agenda ⚙ ▸ **Your agendas** ([Agenda](agenda.md#agendas-on-their-servers)). A calendar read by its web address (a school's timetable, public holidays) is not an account: it is subscribed there, with **Subscribe to a calendar…** ([Calendars by their address](agenda.md#calendars-by-their-address)).
- **Google calendars, contacts and tasks**: **Sign in with Google**, on Google's own page.

Every password field of these forms has **From Bitwarden…** under it, once your password manager is set: the vault opens if it is locked, then its logins are listed by the name the account logs in with, and the one you choose gives its password; the button then says which login it was. That password stays in the field only while the vault is open and the form in view: locking the vault (or its time without use), leaving Add an account, or adding the account empties the field, and Undo and Redo bring nothing of it back, even after you emptied the field by hand. If you typed your own password over it, yours stays, without the vault's behind it. A field the vault never filled keeps what you typed.

On Android, **From this phone's accounts…** (this tablet's, on a tablet), above them, opens Android's own list of the accounts the device knows. A Google address fills the Google form and the mail form, with Google's two ways; any other fills the mail form, whose server Sioul then looks for, and the one for contacts and calendars. Android lends no password: Sioul asks for it once.

Step by step: [The window and signing in](first-steps.md#add-your-mail). Passwords go to your system's keyring, nowhere else, and Sioul talks to your servers over encrypted connections only.

Outlook.com, Hotmail, Live, MSN and Microsoft 365 addresses sign in on Microsoft's own page, in your browser: Microsoft takes no password from other mail programs. A work or school address may need its organisation's approval, once ([The window and signing in](first-steps.md#outlook-and-microsoft-365); [Works with](compatibility.md#mail)).

## Who may reach you {#senders}

Who may reach you, and when, by mail and through other apps' messages, and who is in which circle (safe, restricted, blocked, with addresses, numbers and patterns such as `*@example.org`; your contacts are everyone in your address books): Settings ▸ **What reaches you**, its usual rule, your exceptions (a group of your contacts on a list among them) and **Who is in which circle** ([What reaches you, and when](notifications.md#by-person)). The groups of an address book that someone else can write count there only once you say so, in Contacts ⚙ ▸ **Address books** ([Contacts](contacts.md#address-books)). For one person, their sheet, from their card or a message: **How … reaches you** ([A person's sheet](notifications.md#a-persons-sheet)). What each address is for stays on its card, above: mail to an address for another time waits for that time.

## Encryption

With a key of your own, anyone, an office included, can write to you so that only you can read it, in your own mailbox rather than on their portal ([why](privacy-security.md#why-sioul-encrypts-mail)).

Your OpenPGP keys, to sign and encrypt your messages ([Mail](mail.md#signing-and-encrypting)):

- **Make a key for** an address: a new key, valid three years; its passphrase is made at random and kept in your keyring, so nothing is asked at each message.
- **Import a key…**: a key exported from GnuPG, with its passphrase, asked once.
- **Save the public key**: into your downloads, to give to others.
- **Save the revocation certificate**, for a key made here: a copy into your downloads, to keep somewhere safe, apart from this device. It is what declares the key no longer to be used, should it ever be lost or stolen; anyone who has it can do so. Sioul keeps it beside the key, readable by you alone ([Mail, OpenPGP](mail.md)), and cannot revoke a key yet.
- **Keys of others**, folded: those that came with their messages, or from a file, or found by **Look for their keys** in the writing window. Each serves only the address it came for, or every address of a file you import. A key Sioul kept before 19 October 2026 that names more than one address, in any of its user IDs, serves none until it comes again: its owner's next message, **Look for their keys**, or the file imported again. A key its owner revoked serves none either. **Remove**, beside each, takes it away.

Your own keys stay on this device. They are not shared with your other devices: copy them by hand if you need them there. A security key's public part is the exception: it travels (below).

### Security key

Your OpenPGP keys can stay on a security key, such as a YubiKey or a Nitrokey: it signs and opens your mail itself, after its PIN, and its private keys never leave it. Sioul keeps only their public part. This works on a computer, plugged in, and on a phone or a tablet, held against its back (NFC) or plugged into its USB-C port. On Android it is built and tested against a stand-in card, not yet tried with a real key.

Your other devices learn that public part from the computer that read the key, sealed with the rest of what they share, never a private key nor the PIN. A phone or a tablet then encrypts what you send to you as well, so that you can read your sent mail on each of your devices, and hands your key to those you write to. Read once on the phone or the tablet (**Use a security key**, the key held against its back or plugged in), it signs there too; until then **Sign** stays off there, with why. A phone or a tablet with neither NFC nor a USB-C port that takes a key says "Encrypted to your security key: open it on a computer for now" for a message waiting for the key. Another computer of yours that learned the key so encrypts to you and hands your key out as well, but signs with it only once you plug it in and read it there: until then it says "Read on another computer of yours", and **Sign** stays off. Under your keys it never offers a second key for that address, but **Use a security key**, to read it there.

1. Plug the key in, then choose **Use a security key**. Sioul reads it without its PIN: its name and serial number, and what it signs and decrypts with.
2. Sioul needs the public part of these keys, which the key does not hold. **Look for it** asks the address written on the key, your domain's key directory, then keys.openpgp.org; this tells those servers that someone looks for your key. **Import from GnuPG** takes it from GnuPG on this computer, when it has it. Or **Import a file…**; under **By hand**, the GnuPG command that writes it into a file, ready to copy.
3. Sioul keeps it only when it is the key's own: the same keys, the same public parts. Your security key then signs, alone, for the addresses it names among yours (a key made or imported here for the same address then only opens older mail), and opens what is encrypted to it.

When you send a signed message or open an encrypted one, Sioul asks for the key where you are: plug it in, type its PIN, and touch it when Sioul says so. Keep your finger on the key for a second or two: a brief tap is often not taken, its light says little, and it waits about fifteen seconds. If the key goes away while it signs, nothing is sent and the message stays in Drafts ([Mail](mail.md#signing-and-encrypting)). If the key has one PIN try left (the others spent elsewhere), Sioul sends nothing at first and says so: type the PIN again only if you are sure of it, since a wrong one would lock the key.

On Android, Sioul asks the PIN first, then the key: hold it flat against the back of the phone or the tablet, or plug it into its USB-C port, and keep it there until Sioul says it is done. Held, the tap is the touch, whatever the key's touch setting; plugged in, touch it when Sioul says so, as on a computer. If the key moves away or is unplugged before it finished, Sioul says so, and nothing was sent. NFC switched off offers **Open NFC settings**; a key plugged in is taken all the same. Android asks once, each time the key is plugged in, whether Sioul may use it: refused, Sioul says to unplug it, plug it in again and choose Allow. If another app holds the key (Yubico Authenticator, OpenKeychain), Sioul says so. Sioul reads keys only while it asks for one, and only the key's smart card part: other apps and the key's one-time codes (Yubico OTP) work as before. A code the key types when touched, while the PIN's field waits, is never given to the key as its PIN. The PIN is never kept on the device: you type it for each use, the screen hidden from captures meanwhile. If no key comes within a minute, Sioul forgets the PIN typed and asks it again.

Each key shows what it signs for, whether it asks for a touch, where its public part came from, and when it expires. Sioul says a month ahead that it will expire; once it has expired, mail cannot be signed with it until it is renewed, while older mail still opens. **Renew for two years** renews it with GnuPG on this computer, when GnuPG knows the key: GnuPG asks for the key's PIN in a window of its own, then Sioul says when to touch the key, the finger held a second or two, as GnuPG renews the key and then its subkeys; Sioul then keeps the renewed public part. If the key waited for a touch in vain, Sioul says so, with **Try again**. Where GnuPG cannot (a Flatpak, Android, a computer without GnuPG), the two commands that renew it are under **By hand**, ready to copy. **Look for a newer version** brings the renewed public part from the servers, **Import from GnuPG** from GnuPG, or **Import a file…** from a new export. **Send it to keys.openpgp.org** puts your public key there, after one sentence that says what goes public: anyone can then find it by its fingerprint, and keys.openpgp.org mails each of its addresses a link, which makes that address findable once opened; Sioul sends it only when you press **Send it**. **Forget the PIN now** forgets the PIN Sioul holds. **Stop using this security key** puts it aside on this device; your other computers that read it keep using it until you stop it there too. On a computer, reading the key again takes it back. A phone or a tablet reads it again the same way, held against it or plugged in. A phone or a tablet that cannot reach a key does not offer it for a key read on a computer, since it could not take it back: stop it on a computer that read it, and it leaves the phone too.

Every command Sioul shows, here and elsewhere (to start the smart card service, to install an antivirus or the scans' reader), sits in a field you can select, with **Copy** beside it.

If another program holds the key (GnuPG, most often), Sioul says so and offers **Let GnuPG release it** ([For technical readers](#for-technical-readers)); after its own GnuPG steps, Sioul lets the key go itself. To let GnuPG and Sioul share the key for good, add the line `pcsc-shared` to `scdaemon.conf` in GnuPG's folder (`~/.gnupg`).

When a part of the key has expired, Sioul says which and since when ("Its encryption subkey (B81A…BF8C) expired on 8 April 2025: nobody can encrypt to you with it."), and offers **Renew for two years**, which renews the primary key and every subkey, the expired ones too, then says each part's new date.

Sioul only uses the key: it never asks for its Admin PIN, never changes or unblocks a PIN, never loads or makes keys on it. What was tried so far: [Works with](compatibility.md#logins-and-keys).

## Going further {#going-further}

- **A Google key of your own**: Google gives Gmail's mail access only to apps it has reviewed. Until Sioul's is, **Sign in with Google** for mail takes the client ID and secret of a Google app you make once in Google Cloud (about fifteen minutes; **How to make your Google key** unfolds the steps). A copy of Sioul built without a Google key of its own asks for yours for calendars too; the copies released so far are built without one. A copy built with one shows **Use a Google key of my own**, to tick first. This "key" is an app's name and secret, not a security key ([The window and signing in](first-steps.md#gmail-and-google-workspace)).
- **An app password** for Gmail works too, without Google's sign-in. It needs 2-Step Verification; Google's help says the setting might not be available with security keys as the only second step, for a work, school or other organisation's account (a Google Workspace address), or with Advanced Protection. Changing your Google password revokes every app password.
- **The AI shield's key**, for addresses that let the AI read them first, is kept in the keyring like a password; **Forget the key** removes it ([the Porch](porch.md#a-public-address-protected)).
- **Sharing the security key with GnuPG**: add the line `pcsc-shared` to `~/.gnupg/scdaemon.conf`, and both use the key in turn.

## Why it works this way {#why-it-works-this-way}

Remembering passwords and copying codes are "a very high or impossible burden" for some people with cognitive disabilities, and a password manager is a named remedy (WCAG 2.2, SC 3.3.8; W3C 2021). So each device asks a password once and your system's keyring keeps it, or Bitwarden gives it. Your own key is what lets offices write to you encrypted, in your mailbox rather than behind their portals ([why](privacy-security.md#why-sioul-encrypts-mail)).

Your devices often share one account, and its servers protect themselves: Nextcloud slows, then refuses, every device behind one address after ten failed logins in half an hour, and mail servers accept a few connections per person and address. So Sioul asks little and waits when told. Mail stays on one open connection that the server wakes when something arrives, rather than asking every minute. Calendars and contacts are looked at about every quarter of an hour, each device at a slightly different moment, and only what changed is fetched. A computer reads the sharing's folder each minute while you are at it or things change, then every two, five and ten minutes, and says it still runs every ten minutes rather than each minute ([Sharing](sharing.md#when-the-sync-app-is-late)). When a server asks Sioul to wait (an answer 429 or 503), every part of that device waits until the time it gave, else a minute, then longer each time, up to an hour; the account's line says when it tries again. A password the server refused is never sent again by itself: the account asks you for it once, and nothing is tried until you give it again or refresh everything (F5). Measures and details: [servers.md](../dev/servers.md).

Sioul never hides a refusal and never deletes anything on a server. An item a server refuses is still yours: dropping it quietly would lose work, and deleting on the server to clear the way could lose someone else's. So each one stays on your device, listed with what the server said and what you can do, and every way out acts on this device or sends your item again; the server's own copies are never removed. A refusal that lasts costs less over time without going silent: its retries space out, and its line stays until it is resolved.

More in [what the research says](../dev/research.md), finding 37.

## Compared with other apps {#compared-with-other-apps}

**Your passwords and your keys, kept by your system and your security key.** Sioul keeps account passwords in your system's keyring, where Thunderbird keeps its own store. It lets Bitwarden give an account its password, which no other mail app here describes. It uses OpenPGP keys straight from a security key, without GnuPG, where Thunderbird needs GnuPG and a hidden setting and calls it experimental. Others do more elsewhere: Sioul has no S/MIME, needs a Google key of your own, or an app password, for Gmail's mail, and has not yet tried its Microsoft sign-in with a real Microsoft account; its OpenPGP security key has been tried with a real key on Linux only, and on Android only against a stand-in card.

As of October 2026, from each app's own documentation.

✓ documented; **partly**, with a note; ✗ not found in the app's own documentation (for Sioul: not built); ? not confirmed; — not applicable. Sioul's column was checked against its code.

=== "Everyday"

    | | Sioul | Thunderbird | Gmail | Outlook | Apple Mail | Evolution |
    |---|---|---|---|---|---|---|
    | Google signed in on Google's own page | partly¹ | ✓ | — | ✓ | ? | ✓ |
    | Outlook.com and Microsoft 365 addresses | partly² | ✓ | ✓³ | ✓ | ? | ? |
    | A password manager gives an account its password | ✓⁴ | ✗ | ✗ | ✗ | ? | ✗ |
    | One service of an account switched off, its settings kept | ✓ | partly⁵ | — | ? | ✓ | ✓ |

    1. Google's page opens in your browser. Gmail's mail needs a Google key of your own (a free Google Cloud project, about fifteen minutes, once) or an app password; calendars need a Google key of your own too, in a copy of Sioul built without its own key.
    2. Microsoft's page opens in your browser. Not yet tried with a real Microsoft account. In a copy of Sioul built without its own Microsoft application, an application of your own, registered once (the steps are in the form). A work or school address may need its organisation's approval, once ([Works with](compatibility.md#mail)).
    3. In the Gmail app on a phone.
    4. Bitwarden, read by Sioul itself. Bitwarden itself describes filling only in browsers and on phones.
    5. Calendars only.

=== "Technical"

    | | Sioul | Thunderbird | Gmail | Outlook | Apple Mail | Evolution |
    |---|---|---|---|---|---|---|
    | Passwords kept in your system's keyring | ✓ | ✗¹ | ? | ? | partly² | ✓³ |
    | Your security key when you sign in to Google | ✓⁴ | partly⁵ | ✓ | ? | ? | ? |
    | OpenPGP: making keys, finding others' keys | ✓ | ✓⁶ | ✗ | ✗ | ✗ | partly⁷ |
    | OpenPGP keys kept on a security key | ✓⁸ | partly⁹ | ✗ | ✗ | ✗ | ? |
    | S/MIME certificates | ✓ | ✓ | partly¹⁰ | partly¹¹ | ✓¹² | ✓ |
    | Free software | ✓ GPL-3.0+ | ✓ MPL-2.0 | ✗ | ✗ | ✗ | ✓ LGPL-2.1+ |

    1. Its own password store, protected by a Primary Password if you set one.
    2. Kept by iCloud Keychain, as Apple says for accounts kept in step between your devices.
    3. On Linux.
    4. Google's page opens in your browser, which asks for the key.
    5. Older U2F keys work in its sign-in window; keys that ask for a PIN, and passkeys, are open issues.
    6. Autocrypt in part, which Thunderbird calls "limited compatibility".
    7. Through GnuPG, which makes the keys; Autocrypt and the Web Key Directory since 2022–2023.
    8. On a computer, through the system's smart card service, tried with a YubiKey 5 on 8 October 2026; on a phone or a tablet, held against it (NFC) or plugged in (USB-C), tested against a stand-in card only ([Works with](compatibility.md#logins-and-keys)).
    9. Only with GnuPG installed and a hidden setting turned on; GnuPG then signs and decrypts; called experimental.
    10. Google Workspace editions only, turned on by an administrator.
    11. Described for work or school accounts.
    12. On a Mac.

??? info "Sources"
    - Thunderbird Support: Thunderbird and Gmail, <https://support.mozilla.org/en-US/kb/thunderbird-and-gmail>, read 8 October 2026 (through its latest copy on web.archive.org).
    - Thunderbird Support: Microsoft's OAuth sign-in, <https://support.mozilla.org/en-US/kb/microsoft-oauth-authentication-and-thunderbird-202>, read 8 October 2026 (through web.archive.org).
    - Thunderbird Support: the password manager, <https://support.mozilla.org/en-US/kb/password-manager-remember-delete-change-tb>, read 8 October 2026 (through web.archive.org).
    - Thunderbird Support: the Primary Password, <https://support.mozilla.org/en-US/kb/protect-your-thunderbird-passwords-primary-password>, read 8 October 2026 (through web.archive.org).
    - Thunderbird: bug 1562324, passwords in the system's keystore (open), <https://bugzilla.mozilla.org/show_bug.cgi?id=1562324>, read 8 October 2026.
    - Thunderbird: bug 1444101, security keys in the sign-in window (fixed in 2018), <https://bugzilla.mozilla.org/show_bug.cgi?id=1444101>, read 8 October 2026.
    - Thunderbird: bug 1868343, the PIN of a FIDO2 key in the sign-in window (open), <https://bugzilla.mozilla.org/show_bug.cgi?id=1868343>, read 8 October 2026.
    - Thunderbird: bug 1864917, passkeys (open), <https://bugzilla.mozilla.org/show_bug.cgi?id=1864917>, read 8 October 2026.
    - Thunderbird Support: OpenPGP, how-to and questions, <https://support.mozilla.org/en-US/kb/openpgp-thunderbird-howto-and-faq>, read 8 October 2026 (through web.archive.org).
    - Mozilla wiki: OpenPGP smart cards in Thunderbird (last edited 23 July 2021), <https://wiki.mozilla.org/Thunderbird:OpenPGP:Smartcards>, read 8 October 2026.
    - Thunderbird: the calendar's strings, <https://searchfox.org/comm-central/source/calendar/locales/en-US/calendar/calendar.ftl>, read 8 October 2026.
    - Thunderbird: its licence, <https://searchfox.org/comm-central/source/LICENSE>, read 8 October 2026.
    - Thunderbird Support: automatic account configuration, <https://support.mozilla.org/en-US/kb/automatic-account-configuration>, read 8 October 2026 (through web.archive.org).
    - Bitwarden Help: getting started with the desktop app, <https://bitwarden.com/help/getting-started-desktop/>, read 8 October 2026.
    - Bitwarden Help: what the desktop app supports, <https://bitwarden.com/help/desktop-app-feature-support/>, read 8 October 2026.
    - Bitwarden Help: filling on Android, <https://bitwarden.com/help/auto-fill-android/>, read 8 October 2026.
    - Gmail Help: Gmail in other mail apps, <https://support.google.com/mail/answer/6078445>, read 8 October 2026.
    - Gmail Help: adding other accounts in the Gmail app, <https://support.google.com/mail/answer/21289>, read 8 October 2026.
    - Google Account Help: app passwords, <https://support.google.com/accounts/answer/185833>, read 17 November 2026.
    - Google Workspace Admin: control access to less secure apps, <https://knowledge.workspace.google.com/admin/apps/control-access-to-less-secure-apps>, read 17 November 2026.
    - Google Account Help: security keys for 2-Step Verification, <https://support.google.com/accounts/answer/6103523>, read 8 October 2026.
    - Google Account Help: passkeys, <https://support.google.com/accounts/answer/13548313>, read 8 October 2026.
    - Google Workspace Admin: hosted S/MIME, <https://knowledge.workspace.google.com/admin/gmail/advanced/turn-on-hosted-s-mime-for-message-encryption>, read 8 October 2026.
    - Google Workspace Admin: client-side encryption, <https://knowledge.workspace.google.com/admin/security/about-client-side-encryption>, read 8 October 2026.
    - Google Workspace Admin: hardware key encryption for Gmail, <https://knowledge.workspace.google.com/admin/security/gmail-only-set-up-and-manage-hardware-key-encryption>, read 8 October 2026.
    - Outlook: adding a Gmail account to Outlook for Windows, <https://support.microsoft.com/en-us/outlook/getstarted/add-a-gmail-account-to-outlook-for-windows>, read 8 October 2026.
    - Outlook: accounts synced through the Microsoft cloud, <https://support.microsoft.com/en-us/Outlook/getstarted/sync-your-account-in-outlook-to-the-microsoft-cloud>, read 8 October 2026.
    - Microsoft Purview: e-mail encryption, <https://learn.microsoft.com/en-us/purview/email-encryption>, read 8 October 2026.
    - Microsoft Support: encrypting e-mail messages, <https://support.microsoft.com/en-us/office/encrypt-email-messages-373339cb-bf1a-4509-b296-802a39d801dc>, read 8 October 2026.
    - Outlook on the web: S/MIME, <https://support.microsoft.com/en-us/office/encrypt-messages-by-using-s-mime-in-outlook-on-the-web-878c79fc-7088-4b39-966f-14512658f480>, read 8 October 2026.
    - Microsoft account: Windows Hello and security keys (now redirected to "Configure Windows Hello"), <https://support.microsoft.com/en-us/account-billing/sign-in-to-your-microsoft-account-with-windows-hello-or-a-security-key-800a8c01-6b61-49f5-0660-c2159bea4d84>, read 8 October 2026.
    - Microsoft Learn: an overview of new Outlook for Windows, <https://learn.microsoft.com/en-us/microsoft-365-apps/outlook/overview-new-outlook-windows>, read 8 October 2026.
    - Mail for Mac: adding and managing accounts, <https://support.apple.com/guide/mail/add-and-manage-email-accounts-mail35803/mac>, read 8 October 2026.
    - iPhone User Guide: mail, contacts and calendar accounts, <https://support.apple.com/guide/iphone/add-mail-contacts-and-calendar-accounts-ipha0d932e96/ios>, read 8 October 2026.
    - Keychain Access: what it is, <https://support.apple.com/guide/keychain-access/what-is-keychain-access-kyca1083/mac>, read 8 October 2026.
    - Mail for Mac: personal certificates, <https://support.apple.com/guide/mail/use-personal-certificates-mlhlp1179/mac>, read 8 October 2026.
    - iPhone User Guide: adding and removing mail accounts, <https://support.apple.com/guide/iphone/add-and-remove-email-accounts-iph44d1ae58a/ios>, read 8 October 2026.
    - Evolution Help: a Gmail account, <https://help.gnome.org/evolution/mail-access-gmail-imap-account.html>, read 8 October 2026.
    - Evolution: its Google sign-in's code, <https://gitlab.gnome.org/GNOME/evolution-data-server/-/raw/master/src/libedataserver/e-oauth2-service-google.c>, read 8 October 2026.
    - Evolution: its secret store's code, <https://gitlab.gnome.org/GNOME/evolution-data-server/-/raw/master/src/libedataserver/e-secret-store.c>, read 8 October 2026.
    - Evolution Help: the first run, <https://help.gnome.org/evolution/intro-first-run.html>, read 8 October 2026.
    - Evolution Help: encryption, <https://help.gnome.org/evolution/mail-encryption.html>, read 8 October 2026.
    - Evolution Help: setting up GnuPG, <https://help.gnome.org/evolution/mail-encryption-gpg-set-up.html>, read 8 October 2026.
    - Evolution: its NEWS file, <https://gitlab.gnome.org/GNOME/evolution/-/raw/master/NEWS>, read 8 October 2026.
    - Evolution Help: S/MIME certificates, <https://help.gnome.org/evolution/mail-encryption-s-mime-manage.html>, read 8 October 2026.
    - Evolution Help: the kinds of accounts, <https://help.gnome.org/evolution/intro-account-types.html>, read 8 October 2026.
    - Evolution: its code and licence, <https://gitlab.gnome.org/GNOME/evolution>, read 8 October 2026.

## For technical readers {#for-technical-readers}

- **Connections**: mail over TLS from the first byte (preferred, RFC 8314) or STARTTLS, with no unencrypted setting; a failed STARTTLS ends the connection instead of going on in clear. Certificates are checked as the system checks them, for mail, calendars, contacts and the sharing alike, so an authority your company or your own server installed in the system is trusted by all of them: on Windows and macOS by the system's own verifier, elsewhere against the system's certificates (Mozilla's list when the system has none), with rustls. CalDAV and CardDAV over HTTPS only.
- **Finding the server**: `autoconfig.<domain>`, then `<domain>/.well-known/autoconfig`, then Thunderbird's list of providers by your domain; then, as Thunderbird does, the same list by the names of the servers that receive your domain's mail (its MX records; the list is told the domain, then those names, never the address); then `imap.<domain>` and `mail.<domain>`; then your domain's SRV records (RFC 6186), which nothing signs. What the list gives by those names, a guess and a record are offered only when their server shows a certificate valid for its own name (an alias of a host's server does not), and are said as something to check. HTTPS only, since a settings file fetched in clear could send your password elsewhere. Google Workspace and Microsoft 365 domains are recognised by their MX records. At most 28 seconds in all; a search the network slowed says so. The sending server is found at the first message sent: the domain's HTTPS settings, then the server your mail comes from (465, then 587), then the host's entry, the records (RFC 6186, RFC 8314) and `smtp.<domain>`, each checked, and what DNS names only at the same provider as the receiving server. It is kept once it took a message, never before. Calendars and contacts: the server given, then `.well-known/caldav` and `.well-known/carddav` on your domain (RFC 6764), then the places some providers are known to use, then your domain's own records (`_caldavs._tcp`, `_carddavs._tcp`), followed only inside your domain or your mail server's: any other server they name is shown to you, and no password goes there.
- **Google**: OAuth 2.0 for native apps (RFC 8252): your browser opens on Google's page, the answer comes back to a loopback address on a random port, and PKCE (S256, RFC 7636) with a random `state` proves it is the same program. Mail (IMAP and SMTP, SASL XOAUTH2) has its own grant, apart from calendars, contacts and tasks, so that either can be removed alone. The refresh token is kept in the keyring, the access token in memory only; removing an account revokes its token at Google.
- **The keyring**: the Secret Service on Linux (KWallet, GNOME Keyring), the Keychain on macOS, the Credential Manager on Windows, Android's KeyStore on a phone or a tablet. Each entry is filed under `sioul`, as "*login* on *server*", easy to find, check or remove there.
- **OpenPGP**: RFC 9580, with Sequoia-PGP and its pure-Rust cryptography. A key made here is Ed25519 for signing and Curve25519 for encryption, valid three years, its secret parts encrypted with a random passphrase kept in the keyring. Autocrypt Level 1: your mail carries your key; a key in a sender's header is kept only when it names that sender, public parts only. Others' keys are looked up only when you ask: their domain's Web Key Directory, then keys.openpgp.org, over HTTPS only.
- **S/MIME certificates**: others' are kept from the signed mail they send, or imported (PEM, DER, `.p7c`), and serve to check their signatures and to encrypt to them. Yours comes from a `.p12` or `.pfx` file, whose password is asked once: it signs, encrypts, and opens what is encrypted for you ([Mail signed with a certificate](mail.md#s-mime)).
- **The security key**: OpenPGP card specification 3.4, through the system's smart card service, PC/SC (pcscd on Linux, which most systems start when a program asks; the Smart Card service on Windows; CryptoTokenKit on macOS). The key is opened for one operation, then reset, so that its PIN does not stay given for another program; readers are connected in shared mode. The PIN is kept in memory, encrypted, for fifteen minutes without use, never written. A signature the key makes is checked against its public part before the message goes. Library logging is capped, so that no PIN or session key can reach a log.
- **GnuPG**: its smart card daemon keeps the key for itself after using it, unless `scdaemon.conf` says `pcsc-shared`. **Let GnuPG release it** runs `gpgconf --kill scdaemon`, on that click only, and so does Sioul at the end of its own GnuPG renewal, cleaning up after its own run; gpg starts it again when it needs the key, and asks its PIN again then. Sioul never changes GnuPG's settings.
- **Bitwarden from this page**: the vault opens as from the Sites page. On a computer, the window holds the sites' web profile and Bitwarden's own page that asks a security key, unseen, made the first time one is needed, for the dialogs of both pages; on Android, which has no web engine for it, the master password and a second step other than a key. How the vault is read: [Sites, for technical readers](sites.md#for-technical-readers).
