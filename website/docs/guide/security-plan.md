---
description: A security plan you can live with. Why Sioul asks for strong locks at all, so that letters can come back to mail, secured; how to keep getting in apart from getting back, in three independent layers (what you know, your vault with security keys, a recovery kit on paper in two places); where each of Sioul's own parts sits in that plan; what the plan protects against, most likely first; two security keys that mirror each other, step by step, with one OpenPGP key made offline and kept on paper; what to do when a PIN is blocked; the disk, the phone and S/MIME; what to do, in order, when a security key is lost, the master password is forgotten or every device is gone; and the habits that keep the plan working.
---

# A security plan you can live with {#security-plan}

## In short {#in-short}

Sioul encrypts mail, works with security keys and opens your password manager for one reason: so that the letters of banks, insurers and public offices can come back to your mailbox, secured, instead of being scattered across one portal per office ([why](privacy-security.md#why-sioul-encrypts-mail)). Strong locks bring their own fear: the fear of locking yourself out.

This page is a plan against that fear, made for a tired person. You learn one password. Everything else is written down once, kept in two places, and left alone until the day you need it. The plan separates **getting in**, which you do every day, from **getting back**, which you may never do, so that losing one thing never costs you everything.

Two sections go further, for an evening when you have the energy: [what the plan protects against](#threat-model), the most likely first, and [two security keys that mirror each other](#mirrored-keys), step by step, with what to do when a PIN is blocked. Then [your disk and your phone](#disk-and-phone), and [S/MIME](#s-mime), which Sioul does not have.

Two limits come first. Two security keys that hold the same OpenPGP key have not been tried in Sioul yet, and Sioul's use of a security key held against an Android phone (NFC) has been tested only against a stand-in card, not a real key ([Not built](#not-built-yet)). Test every step of this page yourself before you rely on it.

## Why strong locks at all {#why-strong-locks}

Mail was not built to be private, and organisations answered by building their own "secure mailboxes": each with its login and its code, each a store of millions of people's data, several of which have been breached since 2020 ([the record, each breach with its notice](privacy-security.md#why-sioul-encrypts-mail)). A letter encrypted to a key you hold can sit on any server without being readable, and then it can come back to your own mailbox. For that, your keys and your logins need locks strong enough to trust, and a way back that does not depend on luck.

## What the plan protects against {#threat-model}

A plan answers threats in the order they come. Here they are, the most likely first, with what holds and what does not.

1. **Programs running as you, on your computer.** Every program you start runs with your rights and can read your files: a package's install scripts, which npm runs when the package is installed; a Rust crate's build script, which Cargo compiles and runs before it builds the crate; an editor's extension; an AI agent you let work in your folders. None of them needs a flaw to read a secret key kept in a file in your home folder, and one that waits can note its passphrase the next time you type it. An encrypted key file only delays that by one use. A key kept inside a security key changes the picture: a program can ask it for a signature while it is plugged in and unlocked, never copy it out.
2. **A device lost or stolen while it is off.** Disk encryption holds: without its passphrase or its key, the disk is unreadable. On a phone, Android encrypts your storage under keys that cannot be opened without your screen lock (PIN, pattern or password), and its secure hardware limits how fast guesses can be tried, so that even a short PIN resists. A phone whose bootloader is unlocked, as it often is under a system other than its maker's, boots software its maker did not sign: whoever holds it can change its system. How much that weakens the limit on guesses depends on the phone; a long screen PIN is the side that does not depend on it (this last point is an inference, not a documented fact).
3. **Stolen while on, or asleep.** The disk is open and your session may be only locked. What a security key does then is limited by its PIN and, if you ask for it, by a touch for each use: without a finger on the key, it does nothing. A short time before the screen locks closes the rest.
4. **Backups and sync carrying keys.** A secret key in a file travels wherever that folder goes: a cloud sync, a phone's backup, a disk snapshot, a computer sold. Keys that live only on security keys and on paper travel nowhere.
5. **A forced unlock.** Someone who can compel you, at a border or elsewhere, can ask for your PIN. No lock answers that; what helps is less on the device, and a device turned off, whose disk is closed.

### Phones, computers and security keys {#phones-computers-keys}

- **A computer** runs every program you start with your rights: its main threat is code you ran yourself (1, above).
- **A phone** walls each app off. Android gives each app its own user and its own process, and by default apps cannot reach each other's data; no build script, package or agent runs there as you. So a phone resists the computer's main threat. Its weak points lie elsewhere:
    - An OpenPGP app on a phone keeps its secret key in its own storage, encrypted with its passphrase, not inside the phone's secure hardware. OpenKeychain's FAQ says no app without root privileges can reach it: an exploit that gains root can.
    - Such exploits are made for phones: flaws in messaging apps and browsers that need no click at all, such as the iMessage "zero-click" exploit Google's Project Zero took apart in 2021.
    - A phone gets its security fixes at the pace of its maker or of its system's maintainers, and its bootloader is often unlocked ([above](#threat-model)).
    - A phone goes everywhere with you, so it is lost, stolen or seized more often than a computer (an inference, not a measured figure).
- **A security key** keeps the key where neither threat reaches it: what runs on the computer or on the phone can ask it for one operation, with its PIN and a touch, never copy it.

The way out on a phone: a security key held against it (NFC) signs and decrypts there, so the phone needs no secret key at all. Sioul does this on Android, the key held against the back of the phone or plugged into its USB-C port ([Security key](accounts.md#security-key)); it has been tested against a stand-in card so far, not yet with a real key ([Works with](compatibility.md)). OpenKeychain works with security keys over NFC and USB too.

### The state of the art {#state-of-the-art}

- **Keys that cannot be exported.** A security key's OpenPGP and PIV parts, a computer's TPM, and Android's Keystore in its secure hardware do their work inside the chip. Android's documentation says it of the Keystore: a program that takes over an app "might be able to use the app's keys but can't extract their key material"; Microsoft says the same of a key kept in a TPM. Malware can use such a key while it is there and unlocked, never take it away.
- **A touch for each use.** A YubiKey can ask for a touch before each signature or decryption: even a program that has your PIN gets one operation per touch. A touch proves that someone is there, not what is being signed or decrypted: a security key has no screen to show it. So it makes unattended use harder; it does not make a compromised computer trustworthy, since a program there can hand the key something other than what you meant, and your touch answers it all the same.
- **The primary key offline, subkeys on two security keys, a paper backup.** The primary key, which only certifies, is kept off every device and used only to make, renew or revoke the subkeys; the subkeys that sign, decrypt and authenticate live on the security keys; a paper copy brings everything back. This is what drduh's YubiKey guide recommends, and what [two security keys that mirror each other](#mirrored-keys) does.

Sioul fits this: it uses keys on a security key directly, and keeps only their public part ([Security key](accounts.md#security-key)). A key made in Sioul stays on the device, its passphrase in your system's keyring: well guarded against a device lost while off, less against a program running as you, which works inside your open session.

## Getting in is not getting back {#getting-in-is-not-getting-back}

The common trap is a circle. Your security keys open your password manager, and the password manager holds the PINs of your security keys. Your mail account's password is in the password manager, and the password manager sends its codes to your mail. Each lock is strong, and one lost key or one forgotten password closes the whole circle at once.

The way out of the circle is to give each important account a way back that needs no other account and no security key: a code or a phrase on paper. The locks you use every day stay strong; the way back simply goes around them.

## Three layers {#three-layers}

**1. What you know.** One password, the master password of your password manager, learned by heart. A second one if you share between devices: Sioul's sharing passphrase. Nothing else needs to live in your memory.

**2. Your vault and your security keys.** The password manager holds every other password, and the PINs of your security keys. Two security keys, registered on every account that takes them, are your second step each day: a security key answers only the site it was registered for, so a fake page cannot fool it. One stays on your key ring, the other at home.

**3. A recovery kit, on paper.** The codes and phrases that bring each account back without the two other layers. It is printed or written by hand, kept in two copies in two places (one of them away from home, or in a fire-resistant box), and it opens without any account, any device or any key. A copy on a USB stick is fine too, if it is encrypted with a password that is not kept in your password manager.

What goes into the kit:

| For | What to write |
|---|---|
| Your password manager | its account's e-mail address and its server; its recovery code for two-step login |
| Your mail account | its address; the backup codes of its two-step login; its recovery phrase or recovery file, if your provider offers one |
| Your two security keys | the name you wrote on each; their PINs, the same on both ([why](#same-pins)): FIDO2 PIN; OpenPGP PIN, Admin PIN and Reset Code; the OATH password, if you set one; the PIV PIN and PUK, if you use PIV; the list of accounts where both are registered |
| Sioul, on each computer | the recovery code of what Sioul keeps there ([below](#the-sealed-store-on-a-computer)) |
| Sioul's sharing | its passphrase |
| Your encrypted mail | the paper backup of your OpenPGP key and the passphrase that opens it ([how](#one-openpgp-key)); the public key, `public.asc`, on a USB stick (the paper cannot rebuild the key without it); the key's revocation certificate, printed |
| Your computer's disk | its passphrase, if it is not the one you learn; its recovery key; a backup of its header, on the USB stick ([how](#disk-and-phone)) |
| Your phone | its screen PIN or password, once it is long enough to be forgotten |
| Your master password | your choice: see [Habits](#habits) |

**The kit is itself a critical secret.** Whoever holds its OpenPGP paper and the passphrase written beside it can rebuild your key: read your encrypted mail and sign as you. Whoever holds the revocation certificate can revoke your key. Its codes open your accounts. So protect it from people, not only from fire: somewhere closed, never in the same bag or drawer as either security key, never photographed or scanned into a cloud.

## Where Sioul's own parts sit {#where-sioul-s-parts-sit}

### The sealed store on a computer {#the-sealed-store-on-a-computer}

On a computer, what Sioul keeps is sealed on the disk under a key that your system's keyring holds, and your session opens it ([Your data stays yours](privacy-security.md#what-stays-on-your-computer)). The keyring belongs to layer 1: your session's password opens it. If the keyring ever loses that key (a reinstalled system, a keyring reset), a **way back** opens what Sioul keeps again. **Settings ▸ Sealing** lets you keep any of three, each optional, and change or take them out later:

- **A passphrase**, at least 12 characters, your sharing's if you like. It stays the passphrase of the day you kept it, even if your sharing's changes later.
- **A recovery code**, 52 letters and digits in groups of four, shown once. Sioul asks two groups back from your copy before it counts on it, or reads back the file it wrote. It goes into the kit. A new code replaces the one before: write the new one in the kit, and strike out the old one.
- **Your security key**, with its PIN: each security key Sioul knows on that computer that can decrypt. A key that was reset or given a new encryption key no longer opens it, and the page says so.

Whoever holds the computer's disk and one of these ways back can open what Sioul keeps there, which is why the kit stays away from the computer.

With no way back at all, Sioul can still **Start again from your servers and your other devices**: your mail, agendas and contacts come back from their servers, and what your sharing carries comes back from your other devices. What was sealed is set aside whole, never removed, so that a way back found later still opens it.

On phones and tablets, Sioul seals its files only when you choose it ([On a phone](privacy-security.md#on-a-phone)). A way back can be kept in a sealed phone's Settings ▸ Sealing, but a phone does not ask for one at its start yet: if Android ever lost the key (the app's data moved to another phone, which never takes Android's keys along), what was sealed there stays closed until you type your recovery code, or the passphrase you kept, in Settings ▸ Sealing. Without either, the same page offers **Start again from your servers and your other devices**: what was sealed is set aside, never removed, Sioul opens again empty, and your mail, agendas, contacts and what your sharing carries come back once the phone joins your sharing again with its passphrase.

### The sharing's passphrase {#the-sharing-s-passphrase}

What travels between your devices is sealed with a key made from your sharing's passphrase ([Sharing between your devices](sharing.md#what-it-protects-and-what-it-cannot-hide)). It is kept nowhere and sent nowhere, so nobody can find it again for you. Lost, it costs a new sharing folder, never your data: each device keeps its own copy. It belongs in the kit because, the day every device is gone, it is what lets a new one join the others' folder.

The sharing folder passes changes between your devices; it is not a backup on its own ([Between your devices](without-sioul.md#between-your-devices)). Keep at least one device, or a backup of one computer's Sioul folders.

### Your password manager in Sioul {#your-password-manager-in-sioul}

Sioul opens your Bitwarden vault itself, read only, and never keeps your master password ([Your password manager](accounts.md#your-password-manager)). On a computer, the vault opens with your security key as the second step, or with the security key alone when Bitwarden knows it as a passkey used for encryption; on a phone, with the master password and a code. Each device keeps your accounts' passwords in its own keyring, so a locked or forgotten vault never stops your mail from arriving on a device already set up.

A security key works with Bitwarden in two different ways. **Registered as a second step** (two-step login), it is asked after the master password and never replaces it: it does not unlock the vault on its own. **Registered as a passkey with encryption turned on**, it opens the vault without the master password. That needs a browser and a security key that both support the PRF extension of WebAuthn; Bitwarden documents it in its web app and its browser extension in Chromium-based browsers, up to five passkeys per account, and not for accounts under an organisation's single sign-on, trusted devices or Key Connector. Such a passkey also skips two-step login. Try it before you rely on it: lock the vault and open it once with each key. In Sioul, the vault opened by a real security key has not been tried yet ([Not built](#not-built-yet)).

### Security keys {#security-keys}

One FIDO2 security key serves three purposes in Sioul:

- **Sites**: a site that asks for it gets it, with its PIN asked in Sioul's own dialog ([Security keys](sites.md#security-keys)).
- **Your vault**: as Bitwarden's second step, or as a passkey (above).
- **Encrypted mail**: the key's OpenPGP part signs and opens your mail, and its private keys never leave it ([Security key](accounts.md#security-key)).

FIDO2 and OpenPGP are separate parts of the key, each with its own PIN. Sioul only uses the key: it never asks for the Admin PIN, never changes or unblocks a PIN, and never loads or makes keys on it.

### Encrypted mail and its key {#encrypted-mail-and-its-key}

An OpenPGP key is the one thing in this plan that cannot be made again: mail encrypted to a lost key stays closed. Sioul never shares your own secret keys between devices ([Encryption](accounts.md#encryption)). So the key that matters is best made outside the security key, with GnuPG, copied once to an offline place, then loaded onto your security keys or brought into Sioul with **Import a key…**. A key made on the security key itself cannot be copied, and a key made in Sioul cannot be handed to you as a copy for the kit (not built). For a key made in Sioul, **Save the revocation certificate** gives the paper that says, if it is ever lost or stolen, that the key must no longer be used. Step by step, with GnuPG: [one OpenPGP key on two security keys](#one-openpgp-key).

### Health data {#health-data}

For a health professional, the plan adds a host: whoever keeps your patients' data on their servers must, in France, be certified for it, and sealing changes nothing to that rule. [Health data and a certified host](health-data.md) says how to choose one and how to point every server Sioul uses at it. Your recovery kit then covers that host's account as well: its address, its two-step login's backup codes.

## Two security keys that mirror each other {#mirrored-keys}

Two keys that hold the same things and open with the same PINs: one on your key ring, one at home. Either one opens everything, so losing one is an errand, and you learn one set of PINs, not two. Sioul uses security keys but never sets them up (it never asks for the Admin PIN, never loads keys), so the steps below are done with Yubico's tools and GnuPG, on a calm evening, both keys at hand. The commands are those of a YubiKey 5 and of `ykman` 5; another brand of key has its own tool for the same steps.

### Before you start {#before-you-start}

- **A YubiKey 5 with firmware 5.2.3 or later**, both of them: the OpenPGP keys below (ed25519 and cv25519) need it. `ykman info` shows the firmware version. An older key takes RSA keys only, which this page does not cover.
- **A live USB stick** with GnuPG and `paperkey` ([step 1](#one-openpgp-key)), and a second USB stick for the kit.
- **An evening, both keys at hand.** Each step ends with a test; a step not tested is not done.

### The same PINs on both {#same-pins}

A security key has several parts, each with its own lock:

| Part | What it serves | Its locks | Where to change them |
|---|---|---|---|
| FIDO2 | sites, passkeys, your vault, your disk | the FIDO2 PIN | Yubico Authenticator, **Passkeys**; or `ykman fido access change-pin` |
| OATH | the six-digit codes kept on the key | an OATH password, optional | Yubico Authenticator, **Accounts**, **Manage**; or `ykman oath access change` |
| OpenPGP | your encrypted mail | the PIN (123456 when new), the Admin PIN (12345678), the Reset Code (none when new) | `ykman openpgp access change-pin`, `change-admin-pin`, `change-reset-code`; not in Yubico Authenticator |
| PIV | S/MIME, if you need it ([below](#s-mime)) | the PIN (123456), the PUK (12345678), a management key known to all | Yubico Authenticator, **Certificates**; or `ykman piv access` |
| OTP | a code the key types when you brush it | none | Yubico Authenticator, **Slots** |

"The same" means the corresponding PIN on each key: the FIDO2 PIN is the same on both, the OpenPGP PIN is the same on both, and so on; FIDO2, OpenPGP and PIV each keep their own. This is a trade-off, kept for its ease: whoever learns a PIN of one key knows the same PIN of the other. It costs little when both keys are rarely in the same hands, and it spares you a second set to learn.

Set each value on the first key, then at once on the second, in the same sitting, and write it in your vault and in the kit before you put the keys away. A change made on one key only is a trap for the day you hold the other. The same goes for each later change: both keys, one sitting.

A part you do not use can be turned off (Yubico Authenticator, **Toggle applications**; or `ykman config usb --disable piv`, for instance). The OTP part types a one-time code at a light touch: if no service of yours still uses it as a second step, `ykman otp delete 1` empties it, and stray codes stop landing in your messages.

### Every account on both, at once {#every-account-on-both}

- **Sites and services that take a security key** (FIDO2, WebAuthn, passkeys): register the first key, then the second, in the same visit, each under its own name ("key ring", "home"). Prefer this to a code wherever a site offers it: a code can be typed into a fake page, a security key answers only the site it was registered for.
- **Six-digit codes kept on the keys** (OATH): when the site shows its QR code, scan it with the first key plugged in (Yubico Authenticator, **Add account**), then again with the second, before you type the code that confirms on the site. The codes then match on both keys. An account that sits on one key only gets the same treatment: turn its two-step login off and on again on the site, which shows a new QR code. The site's backup codes go into the kit.
- **Your disk**: both keys, in the same sitting ([below](#disk-and-phone)).

### One OpenPGP key, made once, outside both {#one-openpgp-key}

Mail encrypted to you is encrypted to one key. For both security keys to open it, they must hold the same key, so it is made outside both, once, then loaded onto each. A key made on a security key itself never leaves it: the second key cannot get a copy, and the day that key is lost or reset, the mail encrypted to it stays closed.

1. **Start a live system with the network off.** A live system started from a USB stick (Tails, or your Linux distribution's live image), with no persistence, writes into memory only: what you make there is gone when it shuts down. Install `paperkey` first if it lacks it, then unplug the network cable and turn Wi-Fi off.

2. **Make the key.** In a terminal of the live session:

    ```
    export GNUPGHOME=$(mktemp -d)
    gpg --quick-generate-key "Your Name <you@example.org>" ed25519 cert never
    F=<the fingerprint it shows>
    gpg --quick-add-uid $F "Your Name <other@example.org>"   # each other address
    gpg --quick-add-key $F ed25519 sign 2y
    gpg --quick-add-key $F cv25519 encr 2y
    gpg --quick-add-key $F ed25519 auth 2y
    ```

    The primary key only certifies and never expires; the three subkeys sign, decrypt and authenticate, for two years. The passphrase GnuPG asks protects the key in this session and on paper: write it in the kit.

3. **Back it up on paper.**

    ```
    gpg --armor --export $F > public.asc
    gpg --export-secret-keys $F | paperkey --output key.txt
    cat $GNUPGHOME/openpgp-revocs.d/$F.rev
    ```

    `paperkey` keeps only the secret part, short enough for paper; the public key brings it back to a whole key. Print or copy `key.txt` twice, one for each copy of the kit, and the revocation certificate (the `.rev` file GnuPG made with the key) twice too: anyone who holds it can revoke your key, so it stays in the kit. Copy `public.asc` onto the kit's USB stick: the paper needs it to become a key again, and it is public.

4. **Test the paper before you rely on it**, now, before the session closes. Type the printed `key.txt` back into a new file, `typed.txt`, from the paper itself (`paperkey` notices a mistyped line), then rebuild the key in a separate, temporary GnuPG folder and use it:

    ```
    T=$(mktemp -d)
    gpg --dearmor < public.asc > public.gpg
    paperkey --pubring public.gpg --secrets typed.txt --output restored.gpg
    gpg --homedir $T --import restored.gpg
    gpg --homedir $T -K --with-subkey-fingerprint     # the same fingerprints as gpg -K
    echo test | gpg --homedir $T --trust-model always --encrypt --armor -r $F > test.asc
    gpg --homedir $T --decrypt test.asc               # asks the passphrase, prints "test"
    echo test | gpg --homedir $T --clearsign | gpg --homedir $T --verify
    ```

    The fingerprints must match, the message must come back, and the signature must read "Good signature". paperkey's own page says to check the restore before filing the paper away. If anything fails, print again and test again.

5. **Load the first security key.** Plug it in, then:

    ```
    gpg --edit-key $F
    key 1
    keytocard        # choose the signature slot
    key 1
    key 2
    keytocard        # the encryption slot
    key 2
    key 3
    keytocard        # the authentication slot
    quit             # and answer no to "Save changes?"
    ```

    GnuPG asks the key's passphrase, then the security key's Admin PIN. `quit` without saving keeps the key in this session: GnuPG replaces it with a pointer to the card only when you save. Check with `gpg --card-status`: its signature, encryption and authentication key lines show the fingerprints of your three subkeys (`gpg -K --with-subkey-fingerprint` lists them). `gpg -K` still reads `ssb`, not `ssb>`, since nothing was saved.

6. **Load the second security key.** Unplug the first, plug in the second, and repeat step 5, ending with `save` this time. Then `gpg -K` must read `ssb>` for the three subkeys: the `>` says the secret part is on a card now, no longer in this session.

7. **Test each security key alone.** With the second key plugged in:

    ```
    echo test | gpg --encrypt --armor -r $F > test.asc
    gpg --decrypt test.asc                     # the PIN, then "test"
    echo test | gpg --clearsign | gpg --verify  # "Good signature"
    ```

    Then unplug it, plug in the first, run `gpg-connect-agent "scd serialno" "learn --force" /bye` so that GnuPG uses the key now plugged in, and run the decryption and the signature again. Each key must do both on its own.

8. **Shut the live session down.** The key, its passphrase in memory, everything goes with it. What remains: the paper, twice, and two security keys.

9. **Back on your computer**, if you use GnuPG there: `gpg --import public.asc`, then `gpg --card-status` with a key plugged in. GnuPG remembers which card it saw last; after you switch keys, `gpg-connect-agent "scd serialno" "learn --force" /bye` points it at the one plugged in.

10. **Ask for a touch** on each key, with its Admin PIN:

    ```
    ykman openpgp keys set-touch sig on
    ykman openpgp keys set-touch dec on
    ykman openpgp keys set-touch aut on
    ```

    (`ykman` before 5.1 calls the decryption slot `enc`.) `fixed` instead of `on` keeps the touch even from someone who has the Admin PIN, until the key is replaced. Sioul then says when to touch the key ([Security key](accounts.md#security-key)).

11. **In Sioul**: Accounts ▸ Encryption ▸ **Use a security key**, then **Import a file…** with `public.asc`. Sioul knows each security key by its serial number, and asks for one key by that number when it signs. Two keys that mirror each other have not been tried in Sioul yet.

### Renewing the subkeys {#renewing}

The subkeys expire after two years, and Sioul says so a month ahead. The security keys need nothing: an expiry date lives in the public key. Start a live session again, network off, and bring the key back from paper:

```
gpg --dearmor < public.asc > public.gpg
paperkey --pubring public.gpg --secrets key.txt | gpg --import
gpg --quick-set-expire $F 2y '*'
gpg --armor --export $F > public.asc
```

Type `key.txt` back in from the paper first. Then, in Sioul, **Import a file…** with the new `public.asc`, or **Send it to keys.openpgp.org** and **Look for a newer version** on your other devices. Sioul's own **Renew for two years** needs GnuPG to hold the primary key on the computer, which this plan does not do.

### When a PIN is blocked {#pins-and-holes}

**The factory Admin PIN is a hole.** A new key's Admin PIN is 12345678, written in every manual. With it, anyone who holds the key, or a program on a computer it is plugged into, can give the key a new PIN (`unblock-pin` takes the Admin PIN as well as the Reset Code), so that your PIN no longer protects anything; can turn off the touch; can load other keys onto it. Change it first.

**No Reset Code is a missing way back.** Without one, a blocked PIN has a single way back, the Admin PIN, and three wrong Admin PINs block that too. A Reset Code is a second, separate way back for the PIN, with its own count of tries.

When a PIN is blocked (three wrong tries in a row, by default):

- **The PIN**: `ykman openpgp access unblock-pin`, with the Reset Code, or with `-a` and the Admin PIN; give it its old value back, so that both keys keep the same.
- **The PIN and the Admin PIN both**: `ykman openpgp reset` wipes the OpenPGP part alone and puts its factory PINs back; the key's other parts are untouched. Set the PINs again, the same as the other key's, and load the key from paper in a live session ([steps 1, 6 and 7](#one-openpgp-key), the key brought back as in [Renewing](#renewing)). Nothing is lost: the paper holds the key.
- **The FIDO2 PIN**: eight wrong tries in a row lock FIDO2, and only its reset unlocks it, which removes what it held. Your other key still opens everything: reset this one, then register it again on each account.

Said plainly: a key made on the security key itself, or kept only there, cannot come back. A reset or a loss takes it, and the mail encrypted to it stays closed.

## Your disk and your phone {#disk-and-phone}

**A computer's disk, on Linux.** A disk encrypted with LUKS can open with either security key and its PIN, keep a passphrase, and have a recovery key for the kit. It needs three things: a LUKS2 disk (`sudo cryptsetup luksDump /dev/PARTITION` shows `Version: 2`), systemd 248 or later (`systemctl --version`), and a FIDO2 key with the `hmac-secret` extension (`systemd-cryptenroll --fido2-device=list` lists the keys it can use; a YubiKey 5 has it from firmware 5.2, which the OpenPGP keys above need anyway). Find the encrypted partition (`lsblk -f` calls it `crypto_LUKS`), then, **one key plugged in at a time**, since `--fido2-device=auto` wants exactly one:

```
sudo systemd-cryptenroll /dev/PARTITION --fido2-device=auto --fido2-with-client-pin=yes   # first key plugged in
sudo systemd-cryptenroll /dev/PARTITION --fido2-device=auto --fido2-with-client-pin=yes   # second key
sudo systemd-cryptenroll /dev/PARTITION --recovery-key                                    # shown once: into the kit
```

Each asks a way that already opens the disk, your current passphrase. Then add `fido2-device=auto` to the partition's line in `/etc/crypttab` and rebuild the boot image as your distribution does (`sudo dracut -f` on Fedora). **Test each way before you remove an old one**: start once with the first key, once with the second, once with the passphrase, once with the recovery key. Only then remove a passphrase you no longer want (`cryptsetup luksRemoveKey`, which asks for that passphrase). Then **back up the disk's header**, the part at its start that holds every way in, the recovery key's too:

```
sudo cryptsetup luksHeaderBackup /dev/PARTITION --header-backup-file disk-header.img
```

Copy `disk-header.img` onto the kit's USB stick. If the header is damaged (a partition tool or a format writing over it by mistake), no passphrase, security key or recovery key opens the disk any more; only this backup brings it back. A header backup opens with any passphrase that was valid when it was made, even one removed since: make it once the ways in are final, and again after each change.

On Windows and macOS, the disk's encryption has a recovery key of its own: it goes in the kit too.

**A phone.** Its storage opens with its screen lock: a long PIN or a password, not four or six digits ([why](#threat-model)). It goes in the kit.

## S/MIME {#s-mime}

Sioul checks who signed the S/MIME mail you receive ([Mail signed with a certificate](mail.md#s-mime)); it signs and encrypts with OpenPGP, or with your S/MIME certificate from a `.p12` file. S/MIME is the other standard, used mostly inside organisations: in Outlook and Exchange, with a certificate the organisation usually provides; in Apple Mail, on devices an organisation manages; and by some administrations, such as the justice administration of Lower Saxony, and some banks ([examples](privacy-security.md#why-sioul-encrypts-mail)).

For most people OpenPGP is enough. Encryption only works between two people who use the same standard, and most offices that write to individuals use their portals rather than either. OpenPGP needs no certificate bought each year, and Sioul hands your key to those you write to. When someone requires encrypted S/MIME mail, import your certificate from its file ([how](mail.md#s-mime)). One held by a security key is not read by Sioul yet: for that, use a program that reads it, such as Thunderbird.

If you need it, the certificate's key can live on the PIV part of both security keys, made once and loaded onto each, as with OpenPGP. First change the PIV part's PIN, PUK and management key on both keys (the same values on both):

```
ykman piv access change-pin
ykman piv access change-puk
ykman piv access change-management-key --generate --protect   # a random key, kept on the security key behind its PIN
```

Then import the `.p12` file the certificate came in, on each key. A key's PIN and touch rules are set when it is imported and cannot be changed afterwards, so choose them now: `--touch-policy always` asks a touch for each use, `--pin-policy always` the PIN for each use, `once` once per session.

```
ykman piv keys import --pin-policy once --touch-policy always 9d smime.p12     # key management: encrypted mail
ykman piv certificates import 9d smime.p12
ykman piv keys import --pin-policy always --touch-policy always 9c smime.p12   # digital signature
ykman piv certificates import 9c smime.p12
```

Keep the `.p12` in one place only, under its own password, and its password in the kit.

A certificate is renewed each year or so, and **renewing is done by hand**, on both keys. Importing the new key into 9d overwrites the old one, and mail encrypted to the old one no longer opens with the security key. So first move the old key and its certificate to an empty retired slot (82 to 95). On a YubiKey with firmware 5.7 or later:

```
ykman piv certificates export 9d old-9d.pem
ykman piv keys move 9d 82
ykman piv certificates import 82 old-9d.pem
```

On older firmware, keys cannot be moved: import the old `.p12` into 82 instead (`ykman piv keys import 82 old.p12`, then its certificate). Then import the new `.p12` into 9d and 9c as above, and open one older message to check before you put the keys away.

## When something is lost {#when-something-is-lost}

Read these once, on a calm day. On the bad day, follow them in order and do nothing else first.

### A security key lost {#a-security-key-lost}

1. **Nothing is urgent.** Your other key opens everything, since both were registered. Whoever finds the lost one needs its PIN: a YubiKey's FIDO2 part locks itself after eight wrong PINs in a row, and an OpenPGP card's PIN, by default, after three.
2. **Take the lost key off each account** where it was registered: your password manager, your mail account, your sites. Your kit's list says where.
3. **Your encrypted mail.** If your OpenPGP key was made outside and loaded onto both security keys, nothing is lost. If the lost key held the only copy, the mail encrypted to it can no longer be opened: make a new key and revoke the old one with its revocation certificate (with GnuPG: Sioul cannot revoke a key yet).
4. **With only one key, now lost**: open your password manager with its recovery code from the kit. Bitwarden then turns off every second step of the account and makes a new recovery code: set a new security key as your second step at once, and write the new code in the kit.
5. **Buy a replacement**: give it the same PINs as the other key, load your OpenPGP key onto it from paper ([how](#one-openpgp-key)), register it everywhere and enrol it on your disk ([how](#disk-and-phone)).

What Sioul keeps on a computer is not touched: the keyring still opens it. A security key's way back needs that key and its PIN, so with the key gone, your recovery code remains the way back.

### The master password forgotten {#the-master-password-forgotten}

1. **Nothing stops at once.** Each device keeps your accounts' passwords in its own keyring: your mail keeps arriving, and Sioul needs the vault only to fill a site or to take a password for a new account.
2. **Look for a way in that needs no master password.** Bitwarden cannot recover or reset it, and says so. What remains: a device where your vault is still open; a security key that Bitwarden knows as a passkey used for encryption (it opens the vault in Sioul on a computer too); emergency access, if you set it up with someone you trust beforehand; the hint you set.
3. **Export your vault** from wherever it still opens, before anything else.
4. **If nothing opens it**, the account must be deleted and made again: your passwords then come back one service at a time, through each one's "forgot password" link, which writes to your mail. This is why your mail account has a way back of its own in the kit.

### Every device lost {#every-device-lost}

A fire, a theft, a move gone wrong: your computers and phones are gone, your security keys and your kit remain.

1. **Your password manager**, on a new device: its master password, then a security key, or the recovery code from the kit. Without a second step on the account, Bitwarden sends a code to your mail when you log in from an unknown device: reach your mail first in that case (step 2).
2. **Your mail**: its password from the vault, or its own way back from the kit.
3. **Install Sioul** and join your sharing with its passphrase ([Setting it up](sharing.md#setting-it-up)). What the sharing carries comes back from the folder; your mail, agendas and contacts come back from their servers; each account asks its password once, which your vault gives.
4. **A backup of a computer's Sioul folders**, if you kept one: put it back. Sealed, it opens only with a way back: the new computer's keyring holds no key for it, so Sioul asks for one, and the recovery code from the kit opens it.
5. **Encrypted mail**: plug in your security key and choose **Use a security key** in Accounts. A key that lived only on a lost computer is gone with it, unless its offline copy is in the kit.
6. **Your phone**: install Sioul and join the sharing the same way.

### A keyring lost on one computer {#a-keyring-lost}

A reinstalled system or a reset keyring loses the key that opens what Sioul keeps there. Sioul says so before its window opens and offers your ways back: the passphrase you kept, the recovery code, your security key with its PIN. Without any, **Start again from your servers and your other devices** sets the sealed files aside and starts again. Your OpenPGP key made in Sioul on that computer comes back with a way back: Sioul keeps a copy of its passphrase beside the key, sealed with everything else, so the store's way back opens it too. With **Start again** it is lost, since the key itself is among the files set aside.

## Habits that keep it working {#habits}

- **Register two security keys everywhere.** One lost key is then an errand, not a lockout.
- **Change every factory PIN, the same on both keys.** A YubiKey's OpenPGP part comes with the PIN 123456 and the Admin PIN 12345678, which Yubico says to change, and with no Reset Code; its PIV part comes with known values too. Defaults are public ([why](#pins-and-holes)). One set of PINs for two keys is one set to remember.
- **Keep recovery codes out of the vault.** A vault cannot hold the key to itself: Bitwarden asks you to keep its recovery code outside, and suggests a printed copy.
- **Keep the kit in two places.** A fire, a flood or a burglary takes one place, rarely two.
- **Update the kit when a code changes.** Bitwarden's recovery code changes after each use, and a new recovery code in Sioul replaces the one before. A stale code is worse than none, because you trust it.
- **Keep your mail's way back off its own services.** A provider whose cloud you cannot open once locked out is the wrong place for its recovery phrase; Proton says as much of its own.
- **Make the OpenPGP key that matters outside the security key**, and keep its copy offline, as Yubico's guide does before importing a key. A key made on the card cannot be copied ([step by step](#one-openpgp-key)).
- **Enrol both keys in the same sitting**, every time: an account, a code, a disk. A key registered on one of them only is a hole you find on the bad day.
- **Keep one backup of a computer's Sioul folders.** Sealed, it is safe on any disk or cloud; the sharing folder is not a backup.
- **Turn on your system's disk encryption, and lock your session when you walk away.** What Sioul keeps opens with your session; nothing in Sioul locks beyond it ([Your data stays yours](privacy-security.md#what-stays-on-your-computer)).
- **Read the kit once a year**, on a calm day. Check that each code is still the current one where the service shows it (Bitwarden shows its recovery code in its settings). A plan never looked at drifts away from your accounts.
- **Keep the master password the only thing you learn.** Every other secret is written somewhere; the plan works because memory is asked so little.

**Your master password and the kit.** If you fear forgetting it (an illness, a long break), write it in one copy of the kit, the one in the place you trust most. Whoever finds that copy holds your vault, so the other copy stays without it.

## Not built {#not-built-yet}

- **A copy of an OpenPGP key made in Sioul**, for the kit. Until then, make the key that matters with GnuPG and import it.
- **Revoking an OpenPGP key** from Sioul: GnuPG does it.
- **A way back asked at a phone's or a tablet's start**: the screen that asks for it runs on computers only; there, you type it in Settings ▸ Sealing.
- **The root key kept in the sharing folder itself**, as one more way back.
- **Your security key for your vault on Android**: the vault opens there with the master password and a code.
- **A kit gathered by Sioul**: you write it yourself, from this page.
- **An S/MIME certificate on a security key**: Sioul uses yours from a file only ([S/MIME](#s-mime)).
- **Two security keys that hold the same OpenPGP key** have not been tried in Sioul yet ([step 11](#one-openpgp-key)).
- **Some of this is not yet tried on real hardware**: security keys inside sites and for your Bitwarden vault, on Windows and macOS ([What Sioul cannot protect](privacy-security.md#what-sioul-cannot-protect)).

## Why it works this way {#why-it-works-this-way}

A lock that only works while you remember everything fails exactly when you are ill, exhausted or grieving. The W3C names remembered passwords and copied codes as barriers for people whose memory or executive function is impaired, and password managers as a remedy (WCAG 2.2, criterion 3.3.8). So this plan asks your memory for one password, puts the rest in a vault for daily use, and on paper for the day the vault itself is out of reach. Paper fails in other ways than devices: it needs no battery, no account and no key, and a fire in one place leaves the other copy.

Two security keys that mirror each other follow the same idea. The same PINs on both ask memory for one set, not two; enrolling both in one sitting removes the question of which key holds what; and a key made once, kept on paper, turns a lost or blocked key from a loss into an errand. The threat model comes first because the most likely threat is the least visible one: a program you started yourself, not a thief.

Separating getting in from getting back lets each be as strong as it should. Daily locks can be strict, a security key that no fake page fools, because the way back does not go through them. The way back can be simple, a code on paper, because it is kept where only you go.

??? info "Sources"
    Read on 3 December 2026, except those marked as read on 6 December 2026.

    - Bitwarden, "Recovery codes": what the recovery code does (it turns off every two-step login method, then a new one is made), where it is shown, the advice of a printed copy, and the code sent to your mail from an unknown device without a second step: <https://bitwarden.com/help/two-step-recovery-code/>.
    - Bitwarden, "Lost two-step login device": <https://bitwarden.com/help/lost-two-step-device/>.
    - Bitwarden, "Forgot master password": Bitwarden cannot access, retrieve or reset it; the hint, emergency access, a known device or a passkey: <https://bitwarden.com/help/forgot-master-password/>.
    - Bitwarden, "Log in with passkeys": a passkey used for vault encryption decrypts the vault; passkeys bypass two-step login: <https://bitwarden.com/help/login-with-passkeys/>.
    - Proton, "How to use a recovery phrase": twelve words that reset the password and recover the account's data; not to be kept in Proton's own services: <https://proton.me/support/recovery-phrase>.
    - Yubico, YubiKey technical manual, "FIDO specifics": eight wrong PINs in succession lock the FIDO2 application; a reset destroys its credentials: <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-fido.html>.
    - Yubico Authenticator guide, "Factory reset": one application's reset leaves the others alone; what a FIDO2 reset removes: <https://docs.yubico.com/software/yubikey/tools/authenticator/auth-guide/reset.html>.
    - Yubico, "What is PGP?" and the technical manual's OpenPGP page: the default PIN 123456 and Admin PIN 12345678, to be changed: <https://developers.yubico.com/PGP/>, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-openpgp.html>.
    - Yubico, ykman's OpenPGP commands: the Reset Code or the Admin PIN unblocks the PIN; a reset wipes all OpenPGP data: <https://docs.yubico.com/software/yubikey/tools/ykman/OpenPGP_Commands.html>.
    - Yubico, "Importing keys": a backup of the key, kept offline, before it goes onto the card: <https://developers.yubico.com/PGP/Importing_keys.html>.
    - GnuPG, "The GnuPG Smartcard HOWTO": three wrong PINs in a row block an OpenPGP card's PIN: <https://www.gnupg.org/howtos/card-howto/en/ch03s02.html>.
    - W3C, WCAG 2.2, success criterion 3.3.8: <https://www.w3.org/TR/WCAG22/#accessible-authentication-minimum>.
    - drduh, "YubiKey Guide": an ephemeral live system with networking disabled; the Certify key kept offline and used only to make, renew or revoke subkeys, without expiry; signature, encryption and authentication subkeys on the YubiKey; a paper copy with paperkey; touch policy with `ykman openpgp keys set-touch`; `gpg-connect-agent "scd serialno" "learn --force" /bye` for another YubiKey; renewing with `--quick-set-expire`; three wrong Admin PINs destroy the key's OpenPGP data; a subkey cannot be copied back from the YubiKey; after the transfer the subkeys read `ssb>`; a test with `--encrypt`, `--decrypt` and `--clearsign`; anyone who obtains the backup and the Certify key's passphrase can make subkeys. Read on 6 December 2026: <https://github.com/drduh/YubiKey-Guide>.
    - GnuPG manual, "How to manage your keys": `--quick-generate-key`, `--quick-add-key`, `--quick-set-expire` with `*` for the subkeys; `keytocard` replaces the key with a stub only on `save`, and a key on a card cannot be retrieved. Read on 6 December 2026: <https://www.gnupg.org/documentation/manuals/gnupg/OpenPGP-Key-Management.html>.
    - GnuPG manual, "Configuration files": `openpgp-revocs.d` holds the revocation certificates made in advance; anyone who can read them can revoke the key; print them. Read on 6 December 2026: <https://www.gnupg.org/documentation/manuals/gnupg/GPG-Configuration.html>.
    - David Shaw, paperkey: only the secret bytes, the public key needed to restore, `--pubring` and `--secrets`; corruption in the input detected; verify the restore from the paper before filing it away. Read on 6 December 2026: <https://www.jabberwocky.com/software/paperkey/>.
    - Yubico, ykman's OpenPGP commands, read again on 6 December 2026: `change-reset-code`, `unblock-pin` with the Reset Code or the Admin PIN, `reset` (all OpenPGP data wiped, factory PINs back): <https://docs.yubico.com/software/yubikey/tools/ykman/OpenPGP_Commands.html>. And `ykman` 5.9.2's own help, read on 6 December 2026: the slot names `sig`, `dec`, `aut`; the touch policies `on` and `fixed`; `piv access change-management-key --generate --protect`; `piv keys import`; `config usb --disable`.
    - Yubico Authenticator guide, read on 6 December 2026: what it manages (OATH accounts, passkeys and the FIDO2 PIN, PIV certificates with their PIN, PUK and management key, OTP slots, applications turned on or off; no OpenPGP section), <https://docs.yubico.com/software/yubikey/tools/authenticator/auth-guide/>; adding an OATH account by QR code, a backup key for each account, TOTP codes that match across keys, <https://docs.yubico.com/software/yubikey/tools/authenticator/auth-guide/oath.html>.
    - Yubico, PIV: the default PIN 123456, PUK 12345678 and management key, <https://developers.yubico.com/PIV/Introduction/Admin_access.html>; slots 9c (digital signature) and 9d (key management, encrypting mail), and the retired slots 82 to 95 that keep older decryption keys, <https://developers.yubico.com/PIV/Introduction/Certificate_slots.html>. Read on 6 December 2026.
    - Android Developers, "Android Keystore system": keys used but not extracted, even by a compromised app or system; keys bound to the TEE or a secure element (StrongBox). Read on 6 December 2026: <https://developer.android.com/privacy-and-security/keystore>.
    - Android Open Source Project, "File-based encryption": credential-encrypted storage opens only with the screen lock; guesses rate-limited in hardware by Weaver or Gatekeeper, <https://source.android.com/docs/security/features/encryption/file-based>; "Gatekeeper": throttling of failed attempts in the TEE, <https://source.android.com/docs/security/features/authentication/gatekeeper>; "Device state": an unlocked device boots software not signed by its root of trust, and each change of state wipes the data, <https://source.android.com/docs/security/features/verifiedboot/device-state>. Read on 6 December 2026.
    - Microsoft, "Trusted Platform Module overview": a TPM key can be made unavailable outside the TPM, and the TPM resists guesses. Read on 6 December 2026: <https://learn.microsoft.com/en-us/windows/security/hardware-security/tpm/trusted-platform-module-overview>.
    - systemd, `systemd-cryptenroll`: `--fido2-device=auto`, `--fido2-with-client-pin`, the touch asked by default, `--recovery-key` as the way back when a token is lost, an existing way asked before enrolling, `fido2-device=auto` in `/etc/crypttab`; LUKS2 volumes only; `--fido2-device=` added in version 248; tokens must implement `hmac-secret`; `auto` needs exactly one token plugged in. Read on 6 December 2026: <https://www.freedesktop.org/software/systemd/man/latest/systemd-cryptenroll.html>; and `crypttab`, `fido2-device=` added in version 248, <https://www.freedesktop.org/software/systemd/man/latest/crypttab.html>.
    - cryptsetup, `luksHeaderBackup`: a backup of the header and keyslot area; the backup and a passphrase valid when it was made open the data, <https://man7.org/linux/man-pages/man8/cryptsetup-luksHeaderBackup.8.html>; cryptsetup's FAQ: damage to the header or keyslot area can make decryption impossible, and a header backup is the remedy, <https://gitlab.com/cryptsetup/cryptsetup/-/wikis/FrequentlyAskedQuestions>. Read on 6 December 2026.
    - Bitwarden, "Log in with passkeys", read again on 6 December 2026: a browser and an authenticator that are both PRF-capable, encryption set up for that passkey; the web app and the browser extension in Chromium-based browsers; up to five passkeys; not with Require SSO, trusted devices or Key Connector; without encryption, the master password is still entered, <https://bitwarden.com/help/login-with-passkeys/>. Bitwarden's page on two-step login with a FIDO2 key: the master password first, then the key; two-step login is not asked to unlock a vault already logged in, <https://bitwarden.com/help/setup-two-step-login-fido/>.
    - Yubico, technical manual: the OpenPGP application's ECC algorithms, added in firmware 5.2.3, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-openpgp.html>; FIDO2's `hmac-secret` extension from firmware 5.2, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-fido.html>; PIV keys moved between slots from firmware 5.7, to keep retired encryption keys for older messages, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-firmware-5.7.html>. Read on 6 December 2026.
    - Yubico SDK, "PIN, touch, and biometric policies": the touch policy is a user presence check; PIN and touch policies are set at generation or import and cannot be changed afterwards, <https://docs.yubico.com/yesdk/users-manual/application-piv/pin-touch-policies.html>; ykman's PIV commands: `keys import` with `--pin-policy` and `--touch-policy`, `keys move`, <https://docs.yubico.com/software/yubikey/tools/ykman/PIV_Commands.html>. Read on 6 December 2026.
    - GnuPG manual, `--list-secret-keys`: a `>` after `sec` or `ssb` means the key is stored on a smartcard. Read on 6 December 2026: <https://www.gnupg.org/documentation/manuals/gnupg/Operational-GPG-Commands.html>.
    - Android Open Source Project, "Application sandbox": each app its own user ID and process; by default apps cannot interact with each other. Read on 6 December 2026: <https://source.android.com/docs/security/app-sandbox>.
    - OpenKeychain, FAQ: keys encrypted with their own password; "No app without root privileges besides OpenKeychain can ever access the keys stored in OpenKeychain's database"; YubiKeys over USB and NFC. Read on 6 December 2026: <https://www.openkeychain.org/faq/>.
    - Google Project Zero, "A deep dive into an NSO zero-click iMessage exploit", 15 December 2021: no user interaction required. Read on 6 December 2026: <https://projectzero.google/2021/12/a-deep-dive-into-nso-zero-click.html>.
    - Programs that run as you: the Cargo Book, "Build Scripts" (`build.rs` compiled and run just before the package is built), <https://doc.rust-lang.org/cargo/reference/build-scripts.html>; npm, "scripts" (`preinstall`, `install` and `postinstall` run by `npm install`), <https://docs.npmjs.com/cli/v11/using-npm/scripts>. Read on 6 December 2026.
    - The breaches of organisations' stores and the advice of ANSSI, the CNIL and NIST, each with its source: [Why Sioul encrypts mail](privacy-security.md#why-sioul-encrypts-mail).
