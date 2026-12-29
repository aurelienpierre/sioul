---
description: Privacy and security in Sioul - why Sioul encrypts mail, when banks and offices keep their letters behind secure mailboxes; what is protected by default, without setting anything up; how every message and attachment is checked; how what travels between your devices is sealed; security keys and Bitwarden; what leaves your device and when; what Sioul cannot protect; and how it compares with other apps.
---

# Privacy and security

## In short {#in-short}

Admin mail is where scams aim, and you should not have to be on guard every time you open it. So Sioul protects you by default, without asking you to set anything up. It runs on your devices, keeps your data in ordinary files and open formats in your own folders, its own sealed on a computer's disk, and on a phone if you turn it on, and has no server of its own: nothing reaches the developer. Every message is checked before you see it, nothing loads from the network while you read, and an attachment goes to your antivirus before it opens. What travels between your devices is sealed with a key only you hold, passwords stay in your system's keyring, and a security key can guard your encrypted mail, the sites you keep and your Bitwarden vault.

The formal text, for Google's sign-in among others: [Privacy policy](../privacy.md).

## Why Sioul encrypts mail {#why-sioul-encrypts-mail}

Sioul does not support encryption for its own sake. It is there so that the letters of banks, insurers and public offices can come back to mail, safely, and so that you can stop watching one portal per office.

**The real problem.** Mail was not built to be private. Servers encrypt it between them only when both agree, and an attacker who can delete one line of their exchange can make them send it in clear (RFC 3207, RFC 8461). It then waits, readable, in each mailbox it reaches. The GDPR asks whoever sends personal data to protect it, and lists encryption among the first measures (article 32); the CNIL, France's data protection authority, warns that everyday channels such as mail are "rarely" a safe way to send personal data without further measures, and that whoever has access to the servers on the way may read their content (2024).

**The answer organisations chose.** Each built its own "secure mailbox", behind its own login and its own code, and your own mailbox gets, at most, a note. The tax office's guide says it plainly: an e-mail will tell you that your request was handled, and you must log in to read the answer. The Défenseur des droits, France's rights ombudsman, described what this moved onto people: informing themselves, filling in forms alone, following their mail "sur une ou plusieurs messageries" (on one or several mailboxes); opening a personal space often means accepting that every exchange happens there, so that someone who does not look in time risks losing rights (2022). In 2026 the Défenseur des droits adds that online procedures were built on an idealised user, "disponible, autonome et connecté" (available, autonomous and connected), that the systems for logging in "changent sans cesse" (keep changing), and that without help from family or friends, nearly one person in four, from lost time, discouragement or anxiety, ends up giving up rights they are owed.

Each portal asks you to remember, to plan and to keep track: on average, what ADHD, depression, burnout and PTSD make harder (meta-analyses: Willcutt et al. 2005; Snyder 2013; Scott et al. 2015; a review for burnout: Deligkaris et al. 2014). No study has measured portals in these groups: that they weigh most there is an inference from these findings, not a finding. The W3C, which writes the web's accessibility rules, names remembered passwords and copied codes as barriers for people whose memory or executive function is impaired, and password managers as one remedy (WCAG 2.2, criterion 3.3.8).

**The stores behind the portals were not safe.** These stores gather the data of millions of people in one place, reachable through the accounts of staff, partners and providers. Since 2020:

- 2021: the Paris hospitals (AP-HP) had files stolen from a "secure file-sharing service" they hosted: about 1.4 million people tested for Covid-19 in 2020 ([AP-HP, September 2021](https://www.aphp.fr/actualites/lap-hp-porte-plainte-suite-une-attaque-informatique-sur-son-service-securise-de-partage)).
- 2022: nineteen health professionals' accounts on amelipro, the professional portal of the Assurance Maladie (France's public health insurance), whose e-mail addresses had been compromised, gave out the data of 510,000 insured people ([Assurance Maladie, 17 March 2022](https://www.assurance-maladie.ameli.fr/presse/2022-03-17-infopresse-connexions-non-autorisees-comptes-amel)).
- 2023: a provider of Pôle emploi (now France Travail) was breached: the names and social security numbers of people registered in February 2022, and of former users, may have been taken ([Pôle emploi, 23 August 2023](https://francetravail.org/files/live/sites/peorg/files/documents/Communiqu%C3%A9%20de%20presse/20230823%20-%20POLE%20EMPLOI%20-%20CP%20-%20Un%20prestataire%20de%20P%C3%B4le%20emploi%20victime%20d%E2%80%99un%20acte%20de%20cyber-malveillance-1.pdf)).
- 2024: Viamedis and Almerys, which handle third-party payment for complementary health insurers: more than 33 million people ([CNIL, 7 February 2024](https://cnil.fr/fr/violation-de-donnees-de-deux-operateurs-de-tiers-payant-la-cnil-ouvre-une-enquete-et-rappelle-aux)).
- 2024: France Travail and Cap emploi: attackers using the usurped accounts of advisers at Cap emploi, which helps disabled people into work, reached the data of everyone registered as a job seeker now or in the past twenty years, potentially 43 million people by the CNIL's first figure; in January 2026, the CNIL fined France Travail 5 million euros, finding the advisers' authentication not robust enough ([CNIL, 13 March 2024](https://www.cnil.fr/fr/france-travail-la-cnil-enquete-sur-la-fuite-de-donnees-et-donne-des-conseils-pour-se-proteger); [29 January 2026](https://cnil.fr/fr/violation-de-donnees-sanction-5millions-france-travail)).
- 2026: FICOBA, the register of every bank account in France: a part of it was read from late January to 13 February through the usurped login of an official of another administration ([the ministry's answer to Parliament, 28 April 2026](https://www.assemblee-nationale.fr/dyn/17/questions/QANR5L17QE13264)).
- 2026: France Titres (ANTS), the portal for identity cards, passports, driving licences and vehicle registration: an incident that may have exposed data from 11.7 million of its accounts ([the government, 22 April 2026](https://www.info.gouv.fr/actualite/france-titres-le-point-sur-l-incident-de-securite)).
- 2026: Vacaf, the holiday-aid platform of the family allowance funds (Caf), hosted by an outside provider: a leak of the beneficiaries' data was reported ([Cnaf, 10 October 2026](https://www.caf.fr/sites/default/files/medias/cnaf/Nous_connaitre/Presse/2026/261010%20CPIncident%20de%20cybers%C3%A9curit%C3%A9%20concernant%20Vacaf_0.pdf)).
- Beyond France: one flaw in one file-transfer tool, MOVEit Transfer, was exploited from 27 May 2023 to steal data from the organisations whose servers ran it ([CISA and FBI, 7 June 2023](https://www.cisa.gov/news-events/cybersecurity-advisories/aa23-158a)); at one US company, Change Healthcare, about 192.7 million people were affected ([HHS, 2025](https://www.hhs.gov/hipaa/for-professionals/special-topics/change-healthcare-cybersecurity-incident-frequently-asked-questions/index.html)).

The CNIL sums it up: in 2024, breaches affecting more than a million people doubled in a year; it names compromised logins, phishing and providers among the ways in, and some breaches were found only when the data went on sale ([CNIL, 28 January 2025](https://www.cnil.fr/fr/violations-massives-de-donnees-en-2024-quels-sont-les-principaux-enseignements-mesures-a-prendre)).

**Sioul's answer.** A message encrypted with OpenPGP to the person it is for, and opened by a key that person holds, can sit on any server and cross any network without being readable: a breach of a mail provider on the way, or of your own mailbox, then yields nothing of what the letter says, and no portal holds a store of everyone's messages to take. (The office still keeps its own files: encryption protects the letter, not the office's records.) The GDPR says the same in its own terms: a breach of data made unintelligible to anyone not authorised need not even be told to the people concerned (article 34). On your side, everything stays in one window: your key, on a security key if you like, which never gives it out; your logins, in your password manager; and a security key that a fake page cannot fool. This is what the official advice asks: a password manager (ANSSI, France's cybersecurity agency; the CNIL; NIST, in the United States), a different password for each service, and a second factor, preferably an object you hold (ANSSI). Until offices write this way, the [Sites](sites.md) page keeps their portals in one place: on a computer, each logged in once, its news held for your hours and said in one line on the Porch; on Android, opened in your browser.

**What it cannot do alone.** An office has to send encrypted mail for it to arrive encrypted. Some already take or send it: CERT-FR, the French national computer-emergency team, publishes its OpenPGP key; in 2019, a German savings bank let its customers choose between its portal and S/MIME or OpenPGP mail, read directly in their own mailbox (with a mail program, not with webmail); in 2019 too, the justice administration of Lower Saxony set out how it exchanges S/MIME and PGP mail for administrative matters. Encryption hides what a letter says, not who wrote to whom and when, nor, in Sioul as in most mail programs, its subject. A key lost without a backup takes with it the means to open past messages. And your OpenPGP key on a security key was tried with a real key on a Linux computer only; on Android, held against it or plugged in, only against a stand-in card.

??? info "Sources"
    Read on 18 October 2026. The pages of AP-HP, of the government on France Titres, of HHS and of La Banque Postale refuse automated reading: they were read in the Internet Archive's copies.

    - Mail between servers, encrypted only when both agree: RFC 3207, SMTP over TLS (2002), section 6, <https://www.rfc-editor.org/rfc/rfc3207>; RFC 8461, MTA-STS (2018), section 1, <https://www.rfc-editor.org/rfc/rfc8461>.
    - The GDPR, Regulation (EU) 2016/679, articles 32 and 34: <https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32016R0679>.
    - CNIL, "Sécurité : Sécuriser les échanges avec l'extérieur", 14 March 2024: <https://www.cnil.fr/fr/securite-securiser-les-echanges-avec-lexterieur>.
    - Two banks' secure mailboxes, in their own words: Société Générale ("de façon renforcée par rapport à une boîte mail classique"), <https://particuliers.sg.fr/services-en-ligne/messagerie-securisee-conseiller>; La Banque Postale, <https://www.labanquepostale.fr/particulier/comptes-et-cartes/espaces-clients/messagerie-securisee.html>.
    - A code per portal: a second factor for impots.gouv.fr since June 2025, in the ministry's answer to written question 13264, 28 April 2026, <https://www.assemblee-nationale.fr/dyn/17/questions/QANR5L17QE13264>; strong customer authentication at every bank, Directive (EU) 2015/2366, article 97, <https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32015L2366>.
    - DGFiP, "J'utilise ma messagerie sécurisée", guide sheet 09, January 2026: <https://www.impots.gouv.fr/sites/default/files/media/srp/plsu/fiches/09_impots_gouv_fr_utiliser_messagerie_securisee.pdf>.
    - Défenseur des droits, "Dématérialisation des services publics : trois ans après, où en est-on ?", February 2022, pp. 23 and 58–59: <https://www.vie-publique.fr/files/rapport/pdf/283832.pdf>.
    - Défenseur des droits, "Rapport annuel d'activité 2025", April 2026: <https://www.defenseurdesdroits.fr/sites/default/files/2026-04/ddd_rapport-annuel-2025_20260407.pdf>.
    - Executive function, on average: Willcutt, Doyle, Nigg, Faraone & Pennington (2005), ADHD, a meta-analysis of 83 studies, *Biological Psychiatry* 57(11), <https://doi.org/10.1016/j.biopsych.2005.02.006>; Snyder (2013), depression, 113 studies, *Psychological Bulletin* 139(1), <https://doi.org/10.1037/a0028727>; Scott et al. (2015), PTSD, 60 studies, *Psychological Bulletin* 141(1), <https://doi.org/10.1037/a0038039>; Deligkaris, Panagopoulou, Montgomery & Masoura (2014), burnout, a systematic review of 15 studies, *Work & Stress* 28(2), <https://doi.org/10.1080/02678373.2014.909545>.
    - W3C, WCAG 2.2, success criterion 3.3.8, Accessible Authentication (Minimum), <https://www.w3.org/TR/WCAG22/#accessible-authentication-minimum>, and its explanation, <https://www.w3.org/WAI/WCAG22/Understanding/accessible-authentication-minimum.html>; W3C, "Making Content Usable for People with Cognitive and Learning Disabilities" (2021), <https://www.w3.org/TR/coga-usable/>.
    - The breaches: each organisation's own notice, or the regulator's, linked above; each organisation is named as that notice names it.
    - Passwords and second factors: ANSSI, "Recommandations relatives à l'authentification multifacteur et aux mots de passe" (2021), R33, R34 and its summary for users, <https://messervices.cyber.gouv.fr/documents-guides/anssi-guide-authentification_multifacteur_et_mots_de_passe.pdf>; CNIL, deliberation 2022-100 on passwords, § 32, <https://www.cnil.fr/sites/cnil/files/atoms/files/deliberation-2022-100-du-21-juillet-2022_recommandation-aux-mots-de-passe.pdf>; NIST SP 800-63B (2025), <https://pages.nist.gov/800-63-4/sp800-63b.html>.
    - CERT-FR, its contact page and OpenPGP key: <https://cert.cyber.gouv.fr/contact/>.
    - Sparkasse Rhein-Nahe, "Secure E-Mail - Kundeninformation", September 2019: <https://www.sparkasse-rhein-nahe.de/content/dam/myif/spk-rhein-nahe/work/dokumente/pdf/allgemein/Secure%20E-Mail%20Kundeninformation.pdf>.
    - Niedersächsische Justiz, "Informationen zur sicheren E-Mail-Kommunikation mit der Nds. Justiz", 25 March 2019: <https://cert.justiz.niedersachsen.de/Informationen_externe_Partner.pdf>.
    - What encryption leaves readable: RFC 9580, OpenPGP (2024), section 13.11, <https://www.rfc-editor.org/rfc/rfc9580>.
    - The whole record, each source quoted, and what the sources do not say: [Secure mailboxes and their record](../dev/research/secure-mailboxes.md).

## What is protected by default {#what-is-protected}

### Your data stays yours {#what-stays-on-your-computer}

Sioul runs on your device. There is no Sioul server and no account with us; Sioul sends no statistics, no crash reports and no update checks, and never contacts the developer. Your mail, calendars, tasks and contacts travel only between your device and your own providers.

What Sioul keeps on a computer is sealed on the disk: each file compressed and encrypted under a key your system's keyring keeps, with names that say nothing, so that a lost or stolen disk, or a backup in other hands, gives nothing without your session. Sioul opens it with your session, as any application does: lock your session when you walk away. Inside, each file stays a standard one, and `sioul store export --to <folder>` writes them all out in clear, in the folders below (which programs open each kind, and where this does not hold yet: [Your admin stays usable without Sioul](without-sioul.md)):

| What | Where, on Linux |
|---|---|
| Settings, the senders you let in, safe, neutral, restricted or blocked | `~/.config/sioul/` |
| Mail (one Maildir per address), calendars and contacts (one file per item), drafts, time spent, invoices, medicines, your people, your phone's texts and their media (all of them, sealed) and those written for it to send | `~/.local/share/sioul/` |
| Where each fetch stopped, where the Porch was closed, the doses you marked and each dose's record, the sites' news, the log of an AI agent's calls, what the AI said of a protected address's mail, the calls your phones screened (a month of them), the messages your phone's notifications brought for the apps you send to your computers (a week of them) and the replies you wrote to them from a computer (a week), a dated copy of each agenda you removed | `~/.local/state/sioul/` |
| Your own spam filter: what its training read of your mail, the language model it learned, its table; what you said is spam or not | `~/.local/share/sioul/spam/`, `~/.local/state/sioul/spam/` |
| Sioul's own lists: projects, client profiles, budgets, the bank's lines, money movements, contracts, the lists of your papers and letters with the letters' texts (plain text files you may edit by hand); a dated copy of what moved, until thirty days after you take the old files out of your notes folder | `~/.local/share/sioul/records/`; `~/.local/share/sioul/moved/` |
| Notes, in clear | your notes folder, wherever you chose it |
| Your papers' files; your letters' scans, in clear | the papers' and the letters' folders, `~/Documents/Papers` and `~/Documents/Letters` unless you chose others |

Your notes, papers and letters stay plain files, outside what Sioul seals, so that Obsidian, Nextcloud Notes, your file manager and your system's search keep reading them. You may place one of those folders inside Sioul's own folders: it is then sealed with the rest, and the window says what that gains (unreadable on the disk without your session, carried sealed) and what it loses (other programs no longer read it; getting the files out takes Sioul or its export). On a phone, Sioul seals them when you choose it ([On a phone](#on-a-phone)).

On a device that used Sioul before version 0.0.12, Sioul's lists, your papers and your scanned letters are in your notes folder until you move them out of it ([Where Sioul keeps its lists](sharing.md#where-sioul-keeps-its-lists)). On Windows, Sioul's settings are in `%APPDATA%\sioul`, its data in `%LOCALAPPDATA%\sioul`, and what Linux keeps in `~/.local/state/sioul/` in `%LOCALAPPDATA%\state\sioul`; on macOS, its settings and its data are in `~/Library/Application Support/sioul`, and what Linux keeps in `~/.local/state/sioul/` in `~/Library/Application Support/state/sioul`. On Linux and macOS, Sioul makes its own folders yours alone each time it starts: other accounts on the same computer cannot open them. Your notes, papers' and letters' folders keep the permissions you gave them.

**Passwords**, Google's access, the keys and tokens of the services you turn on, and passphrases go to your system's keyring: GNOME Keyring or KWallet on Linux, the Credential Manager on Windows, the Keychain on macOS; on Android, encrypted with a key that its KeyStore keeps. Never in a plain file. On Linux, a keyring that does not answer within ten seconds (a minute and a half while you type its password to unlock it) is given up for that time, said, and asked again at the next turn: Sioul never stays stuck waiting for it.

**The first sealing, step by step** (since 0.2.6). The first time Sioul seals what it keeps on a computer, a screen says first what is sealed (everything in Sioul's own folders) and what stays in clear (your notes folder, papers and letters kept outside them, and a few working files other programs read). Then two steps: **a recovery code, required**: make it, then Copy, Save as file… or Print… (a PDF opened in your PDF reader), and tick that you have kept it away from this computer; then **a passphrase, optional**. Sealing itself needs nothing typed: your keyring keeps the key. Nothing is sealed until you press **Seal now**, and the progress shows file by file. Once sealed, that screen offers only the ways back you have not kept yet; a way kept is changed or taken out in Settings ▸ Sealing. Every field there, as everywhere in Sioul, has a menu on a right click or a long press: Cut, Copy, Paste, Select all.

**A way back to it**, if you like. Your keyring keeps the key that opens what Sioul keeps on your computer. Settings ▸ Sealing lets you keep a way back in case the keyring ever loses it: a passphrase (your sharing's, if you like), a recovery code to write down, or your security key with its PIN. Each one says what it protects against, and none is needed. With none kept, the page says what a lost key would cost: your mail, agendas and contacts come back from their servers, and what your sharing carries from your other devices. When Sioul starts and your keyring is not open yet, it says "Sioul waits for your keyring to open." and goes on by itself; if the keyring refuses to keep the key the first time, what Sioul keeps stays in clear for now, Sioul says so once with the keyring's reason, and it tries again at each start; if the keyring lost the key, it asks for a way back, or starts again from your servers and your other devices once it has said what it sets aside: what was sealed, whole, never removed. A way back found later opens it again (`sioul store reopen`), and `sioul store export` writes it out in clear. A passphrase you kept stays the one of the day you kept it, even if your sharing's changes later; a security key reset, or given a new encryption key, no longer opens it: the page says so, and you keep it again. The same page changes the passphrase (after the current one, or your keyring's answer), makes a new recovery code (the one before stops working once you say you kept the new one), writes a copy in clear into a folder you choose, checks every file, and puts everything back in clear: Sioul then stays open and does not seal again by itself ([Sealing](settings.md#sealing)). Where each way back fits among your other recovery codes, and what to do when a key, a password or every device is lost: [A security plan you can live with](security-plan.md).

#### On a phone {#on-a-phone}

What Sioul keeps on a phone lies in the app's own storage, which no other app reads and which Android encrypts while the phone is off. Settings ▸ Sealing offers to seal it too, as on a computer: **Seal what Sioul keeps here…** asks first for a recovery code, kept as on a computer, then **Seal now** seals each file under a key that Android's keystore keeps for Sioul alone. It takes a few minutes and Sioul stays open meanwhile; you can lock the phone or open another app, and a quiet notification shows how many files are done, with **Stop for now**. Stopped (by you, the battery out, Sioul closed), what is sealed stays sealed and the rest stays in clear, nothing lost: it goes on where it stopped with **Go on** on the same page, or by itself at the next start. The phone's card in Settings ▸ Devices then says it is sealed. **Put it back in clear…**, on the same page, writes every file back in clear where it lies; stopped half way, it either finishes at the next start or leaves the phone sealed as it was, never half of each. Sioul then closes, and you open it again.

Three things stay outside the sealing, under Android's own encryption alone: **the doses' alarms, the wake-up list and the call screening's table**. The home screen's card, the call screening's notes and the texts' results Android hands Sioul are sealed apart, under another key that Android's keystore keeps.

What the seal guards: a copy of the app's storage taken off the phone (a backup, a repair, a move to another phone, which never takes Android's keys along): nothing sealed opens there. What it does not guard: a phone that is on. Both keys open without your PIN, so that Sioul works while the screen is locked; once the phone was unlocked after it started, a program that manages to act as Sioul (a flaw, a rooted phone) opens what is sealed. No other app reads any of it: Android keeps each app's storage to itself.

**Why it works this way.** On a computer the key lives in your session's keyring, which opens when you log in, so Sioul seals at its first start, once you have kept a recovery code: a keyring can be lost (a new system, a reset), and before 0.2.6 the sealing came first and the ways back after, so that it was not clear what had been sealed, nor which step was needed (a report from use on Windows, 8 December 2026). On a phone the key lives in Android's keystore, which no other app reaches: sealing adds a guard against a copy of the app's storage (a backup, a repair), not against someone who holds your unlocked phone, and the phone does a little more work at each read. So it is offered rather than imposed, and you can go back. The doses' alarms, the wake-up list and the call screening's table are read by small parts of Sioul that run on their own, at the moment an alarm or a call comes, without Sioul's window or its key: they stay outside so that nothing there waits. The wake-up alarm rings even before you first unlock the phone after a restart; the doses' reminders and the call screening start once you have unlocked it, as before the sealing.

#### Your disk's encryption {#your-disk-encryption}

Your system's disk encryption still matters: it covers everything else on the disk (your notes, papers and letters, the sites' browser profile, what other programs keep, and the old blocks of files Sioul wrote before it sealed them). If it is not on yet, turn it on: BitLocker or device encryption on Windows, FileVault on macOS, the encryption your Linux installer offers. Android phones encrypt their storage already.

### Every connection encrypted {#every-connection-encrypted}

Your mail, calendars, contacts, your Bitwarden vault and the lookups of encryption keys always travel encrypted, and each server's certificate is checked as your system checks it, against your system's own certificates (the list of authorities that Mozilla keeps, built into Sioul, only where a system has none): an authority your company or your own server installed in your system is trusted for all of them. There is no setting to send them in clear. The password of your calendars and contacts goes only to your provider's servers: an address on another server, named in their answers, is never asked. Google's sign-in happens on Google's own page, in your usual browser, with whatever Google asks there (your password, your security key, a passkey): Sioul never sees your Google password, and receives Google's answer on your own device only.

### Every message checked {#every-message-checked}

When a message arrives, Sioul checks it itself, through your system's DNS:

- **SPF**, on the server that handed the message to your provider;
- **DKIM**, each signature against the key its domain publishes, checked at arrival, since keys change;
- **DMARC**, with the domain's own policy;
- **ARC**, for forwarded mail, and the sending server's **reverse DNS**.

The results are kept with the message, under a name only your copy of Sioul uses, so that no sender can write results that pass for Sioul's. A message is then **verified**, **not verified** (with the reason), or **forged**. A signature vouches for the sender when it comes from the sender's own organisation: `mail.example.org` signs for `shop.example.org`, while two names under a suffix shared by many owners, such as `github.io`, stay strangers to each other (the Public Suffix List tells which). Forged mail is set aside, with the reason; nothing is deleted. Your provider's spam verdicts count too, for strangers' mail only ([below](#your-own-spam-filter)).

**Old mail is never taken for a forgery.** Keys change and servers move: a message checked long after it arrived (more than a week; a first sync of old mail, a message moved) may no longer verify, though nothing in it changed. Such a late check keeps only what passes; what your provider recorded when the message arrived, and Sioul's own check at arrival, count for the rest. A later check can confirm a message, never condemn it.

**A copied address is not enough.** A message that nothing authenticates (it fails SPF and DKIM, and nothing vouches for it) is treated as a stranger's, whatever address it shows. Someone who writes from your bank's address, or a friend's, does not get their place on the Porch, their hours, or their protection from the spam filter.

**Borrowed names** are caught: a sender calling itself after a bank, a public service, or your own domain, from an address that is not theirs, is set aside. A brand whose name is also an everyday word or a place (Apple, Amazon, Orange, La Poste…) counts only when it stands alone or beside the words of a service, such as "Apple Support", "Amazon.com" or "Service client Orange", so that "Orange County Library" or "Café de la Poste" borrow nothing; any other brand counts wherever it is in the name. Look-alike letters (a lowercase l for a capital I, a 0 for an O, Cyrillic letters) do not hide the name. Look-alike *domains*, such as a bank's name with one letter changed, are not caught yet.

**The codes you ask for** come at once, whatever the time. If their sender is not verified, Sioul says to use them only if you just asked that site for one, since fake codes are a phishing trick; a forged one is set aside.

### Reading safely {#reading-safely}

**HTML mail** is shown with its paragraphs, lists, bold text, links and pictures, and its tables when they are tables, and nothing else: no styles, no scripts, no forms. The pictures a message carries show at once; those it would fetch from the network wait until you ask, for that message or for a verified sender, and a setting loads them always, or never ([Mail](mail.md#reading)). Pictures marked tiny or hidden, which only report the opening, never load. Sioul never sends a read receipt either.

**Names and titles** that come with your mail and your calendars (a sender's name, a subject, an event's title from a shared calendar or an invitation, a contact's or a folder's name) are shown as plain words wherever they appear: a picture's tag hidden in one shows as it is written, and loads nothing. A message, however large or strangely built, opens on its own, the window saying so meanwhile, and never holds the window.

**Links** show their full address before they open: under the pointer, or after a first tap on a touch screen. Only web and mail links open. A mail link starts a message to its address alone, without the subject or text it would fill in for you.

### Attachments and the antivirus {#attachments-and-the-antivirus}

An attachment is checked before it opens or is saved, by your system's own antivirus:

- **On Linux and macOS**: ClamAV, when it is installed ([Install](install.md#the-packages)).
- **On Windows**: Windows' own antivirus, Microsoft Defender or the one you installed, through the Antimalware Scan Interface, else through Windows' attachment service, which gives no verdict: a file it lets through is said not checked. Above a message's attachments, Sioul names the antivirus Windows names, or says that Windows does not say, or that none is turned on.

When a threat is found, nothing opens, and the copy is deleted. A program, a script, a shortcut or an installer is never started from a mail, even checked: save it if you trust it. On Windows and macOS, a file you open or save from a mail carries your system's mark that it came from the Internet, so that Office opens it in Protected View and macOS checks it before it runs. The attachments of mail set aside are not opened at all.

Without an antivirus, or when it gives no answer, Sioul does not refuse: it says the file was not checked and may be dangerous, asks once before opening or saving it (**Open it unchecked**), and says how to get one or turn one on. A file larger than the antivirus scans (ClamAV stops at its limits on a file's size and on what an archive holds) is never called clean: Sioul says it was not scanned because it is too big, and asks the same way. Android has no antivirus for Sioul to ask: attachments are not checked there, and Sioul says so rather than asking each time. The app you choose reads that one file and nothing else of Sioul's, and Android's installers never open.

### Your own spam filter {#your-own-spam-filter}

Sioul's own spam filter runs on each of your devices, your phone too: each judges the strangers' mail it fetches with the table it holds. Each also learns from your own mail, when you press **Train now** and again by itself once a week while that device charges and is idle: a computer while Sioul runs on it, a phone or a tablet in its background step, while it shares with your other devices and keeps in step in the background ([Mail, Your own spam filter](mail.md#your-own-spam-filter)):

- **What training reads**: every folder of every address (a Microsoft one only once named under **Train now** at your last press, a work or school one never) but the trash, drafts and sent mail (from Gmail's All Mail, only the archived mail that no other folder holds, never your own), without changing anything on the server. Of each message it keeps the headers, the names and types of its parts and the start of its text, never the attachments themselves; to check its sender as Sioul checks the mail it stores, it reads each message of up to 2 MB whole, in memory only, keeps only the results, and asks your system's DNS about the sender's domain. What it keeps stays on this device (`~/.local/share/sioul/spam/corpus/`), so that junk stays known after your provider empties its junk folder.
- **What it learns**: a language model of your mail's words, kept beside it (`language.bin`). It holds the words of your mail in plain text: it never leaves this device.
- **What travels**: what you said, below. Its table, the result, stays on the device that made it, as do your topics' table; while one of your devices does not learn (an older Sioul, a new device not trained yet, one whose training is switched off or stopped by its guard), the newest of both tables still goes to it through your folder, while the sharing's part **Spam filter** is on, sealed like everything there: numbers, the words as hashes, never in plain text.
- **What you said**: **Junk**, **Not junk**, **Spam**, **Not spam** and blocking a sender from a message add a line to this device's record (`~/.local/state/sioul/spam/labels/`), each message the filter moves into a Junk folder another (`~/.local/state/sioul/spam/moved/`), and each it flags where it is another (`~/.local/state/sioul/spam/flagged/`): when, where, which message by its number and its Message-ID, spam or not; never a word of it. Each device keeps its own; they travel sealed to your other devices, so that a message you said is not spam on one is never flagged again on another.
- **Outside material**, if you import some (`sioul spam import`): the subjects and texts of mail labelled elsewhere, kept on that computer only, apart from your mail (`~/.local/share/sioul/spam/external/`), yours alone, never shared; `sioul spam import --remove` takes it away.
- **What it asks your device**, to train by itself: whether it is on mains power, saving power, idle or locked (Android: its screen off), whether your connection is metered, and the battery's temperature where the system says it, from the system's own services; asked on this device, kept nowhere, sent nowhere.
- **Nothing to anyone else**: no server, no AI of Sioul's. Its numbers are totals only; the words that weighed in one message are for you, in your own terminal (`sioul spam why`), never offered to an AI agent. An AI agent you connect yourself can run the filter's tools, which list its worst mistakes by sender and subject, with codes and account numbers masked, unless you keep those tools from it ([Using an AI agent](ai-agent.md#the-spam-filters-tools)).

To forget it all, delete `~/.local/share/sioul/spam/` on each device.

### Sites, Bitwarden and security keys {#sites}

A security key cannot be fooled by a fake page: it answers only the site it was made for. That is why Sioul lets you use one wherever you sign in.

The sites you pin live in one browser profile of Sioul's own, apart from your usual browser. Their notifications are kept by Sioul. The microphone, the camera and sharing the screen are allowed per site, by you; your location is never given, nor the list of your computer's fonts, which sites use to tell computers apart. Downloads go to your downloads folder.

A site that asks for a security key gets it (FIDO2 and WebAuthn: a YubiKey, a Nitrokey), and so do the passkeys kept on it; the key's PIN is asked in Sioul's own dialog. Passkeys kept in a phone or in the system do not work in Sioul's sites on Linux and macOS.

Logins come from your Bitwarden vault, opened by Sioul itself, read only: nothing is ever written to it, your master password and keys are never kept, and the logins stay in memory until you lock the vault, until the time without use that you chose has passed, or until Sioul closes. Your Bitwarden account is set once, in **Accounts ▸ Your accounts**, under **Password manager**: the Sites page fills logins from it, and the account forms can take a password from it. On a computer, from Accounts or from the Sites page, the vault can open with your security key, as its second step, or alone when Bitwarden knows the key as a passkey. A login made for another domain says so, so that a look-alike site shows. See [Sites](sites.md).

On Android, a site opens in a screen of Sioul's own, on Android's web engine, with one store of logins kept on that device alone, third-party cookies refused and https only; where the phone's engine cannot carry it, in your browser, with its own protections ([Sites](sites.md#on-a-phone-or-a-tablet)).

### Encrypted mail {#encrypted-mail}

With OpenPGP, Sioul signs and encrypts your messages as you send them, decrypts and checks those you receive, and gives your public key to those you write to (Autocrypt). It keeps a sender's key only from a message it verified, so that a forged message cannot slip in a key for someone you write to. It looks for someone's key on the network only when you ask (**Look for their keys**), since that tells a server to whom you write.

Your secret keys stay on the device they were made on. A key kept on a [security key](accounts.md#security-key) never leaves it: the key signs and opens itself, after its PIN, which Sioul keeps in memory fifteen minutes without use on a computer, asks for each use on Android, and never writes or logs anywhere. Sioul only uses the key: it never asks for its administration PIN and never changes what is on it. See [Mail](mail.md#signing-and-encrypting).

When you answer or forward an encrypted message, the copy Sioul keeps with your draft stays encrypted, as it came. It opens only when you press **Send**, in memory, with the same PIN as the signature, and its quote leaves encrypted. Sent without encryption, your answer goes without the quote, and a forward does not go: the window says so as soon as you untick **Encrypt**. On a device where no key of yours opens it, such as a phone or a tablet with neither NFC nor a USB-C port for your security key, the draft says so, the copy stays encrypted, and an answer sent from there goes without the quote. What you type in your answer is kept as any draft is: in clear on each of your devices, and sealed in the folder between them. Encrypting it too would make each draft ask for your key, and a phone or a tablet could not open it. Its copy in your server's Drafts folder, which other mail programs read, is encrypted to your own key, its subject too, **Encrypt** ticked or not, or not written there at all when your key is not on that device, and the message you answer never goes into it ([Mail](mail.md#writing)).

The subject of an encrypted message stays readable, as in most mail programs today.

### Between your devices {#between-your-devices}

Each device keeps its own data. What must travel between your computers and your phone goes through a folder your own sync app carries (Nextcloud, Dropbox, Syncthing, Google Drive, OneDrive…), sealed on your device before it is written there, with a key made from your passphrase. There is no server of ours in between. The folder's server sees which device wrote, when and how much, and the size of each sealed note or paper; never what. Nothing that happens in that folder, a file damaged or deleted, can take data away from your devices. A notification's words travel only if you turn on **Messages from your phone** on the phone, for the apps its list names, a week at most ([On your computers](notifications.md#messages-on-your-computers)). How it works, what it protects and what it cannot hide: [Sharing between your devices](sharing.md).

### Pictures sent by text {#pictures-sent-by-text}

A picture you attach to a text on a computer is written again there, from its pixels alone, before anything leaves it ([Conversations](texts.md#pictures-and-files)).

- **It keeps** what it shows: turned the way the camera was held, in standard colours (sRGB), at most 1,600 pixels on its long side, as a JPEG.
- **It loses** everything else a camera, a phone or an editing program writes in a picture's file: the GPS position where it was taken, the camera or phone that took it, the time, the settings, comments, captions and keywords (EXIF, XMP, IPTC, a PNG's texts), and its colour profile. Its file's name never goes either: the message calls it `image1.jpg`.
- **An animated GIF** keeps its frames alone: its comments and other programs' blocks (XMP, a colour profile) go.
- **A video, a sound or a contact card** goes as it is, with whatever its file holds (a video can hold where it was filmed, a sound its tags): attach one only where you would send it by mail.

It is then sealed as all your texts' media are, travels through your own sharing to your phone, and your phone sends it through your carrier to the other person's phone: your carrier and theirs carry it, as any multimedia message.

### AI, only if you ask {#ai-only-if-you-ask}

Sioul connects no AI by itself.

An AI agent you connect, such as Claude Code, can read what you open to it on this device and prepare tasks, events, notes and drafts: each project is closed to agents until you open it, and things in no project are closed unless you open them ([Choosing what an agent sees](ai-agent.md#choosing-what-an-agent-sees)); each of your people is closed until you open them on their page, and their health has a switch of its own there, off until you turn it on ([Your people](contacts.md#household)): protections you set case by case, by what the agent is and how much you need it, never refusals written into Sioul, and no agent can turn one on. It cannot send mail or texts, make payments, issue invoices or read a password. At your request, it can change what you opened to it, delete your own events, tasks, financial records, drafts, time noted and routines, and put a message in the trash; it deletes mail for good only if you allow it. One-time codes, card numbers and bank account numbers are hidden from it; the company behind it receives what it reads. It can also run your own spam filter's tools, which read your mail servers without changing anything there; you can keep these tools from agents. See [Using an AI agent](ai-agent.md).

**The assistant**, inside Sioul's window, is such an agent: what you write to it and what it reads for you go to the provider you chose, with your own key, or to a model on your own computer, and codes and passwords are always masked for it ([The assistant](assistant.md)).

For an address you protect against harassment, **Let the AI read it first** is off unless you turn it on. Then Sioul sends Anthropic, with your own key, each message in that address's inbox, from anyone, those already there included: its subject and the first 4,000 characters of its text, masked as an agent gets them: codes, sign-in links, account, card and social security numbers hidden, and a message that gives a password withheld whole. See [the Porch](porch.md#a-public-address-protected).

### A public address {#a-public-address}

An address you publish can be protected against harassment: its mail is read on your device before you see it, and hostile messages are set aside without their words being shown. See [the Porch](porch.md#a-public-address-protected).

### Your mail server {#your-mail-server}

Fetching changes nothing on the server: no message is marked read by being fetched. Sioul writes there only when you act: opening a message marks it read, as any mail program does; archiving, deleting, junking and moving happen ten seconds after you asked, so that **Undo** can stop them. Mail leaves only when you send it, or when you ask a mailing list to let you go. Removing an account removes its password, not its mail.

## What leaves your device, and when {#what-leaves-your-computer-and-when}

| To | What | When |
|---|---|---|
| Your mail provider | your mail: fetched, filed as you ask, sent when you send | always: it is your mail |
| Your calendar and contacts server, or Google | your calendars, tasks and contacts, both ways | always |
| Your mobile carrier, through your phone | a text or a multimedia message you send from a computer, its pictures written again without their details | when you send one |
| The sites you pin | what any browser sends them | when they are open |
| Your provider's own settings page | your address, to find the server | when you add an account, when the Accounts page looks at what an address's server offers, and at the first message an account sends without a sending server kept |
| Thunderbird's list of providers | your address's domain, then the names of the servers that receive its mail, never your address nor another of your domains | when you add an account, when the Accounts page looks at what an address's server offers, and at the first message an account sends without a sending server kept |
| A server named in your domain's records, or guessed from its name | an encrypted handshake and nothing else, to check its certificate (on the ports that need it, the protocol's own request to start encrypting first: nothing of yours); when the Accounts page looks, also a request for its calendars' well-known address and for a Nextcloud's status page, with nothing of yours | when you add an account, when the Accounts page looks at what an address's server offers, and at the first message an account sends without a sending server kept |
| Your system's DNS resolver | lookups of senders' domains, to check them; your own domain's mail servers and service records, to find your server | when mail arrives, and when your spam filter's training downloads your mail; when you add an account, when the Accounts page looks at what an address's server offers, and at the first message an account sends without a sending server kept |
| A mailing list's own unsubscribe address | a one-click request, with nothing of yours but what the list wrote in it; or a short message to that address, from yours; or its page, in your browser | only when you choose **Unsubscribe**; the one-click request alone also when you say **Spam** on a message from a proven sender (a switch in the Mail page's ⚙), or choose to [leave the lists of the mail you called spam](mail.md#unsubscribing), each with ten seconds to undo |
| Open-Meteo | the coordinates of the place you chose, rounded to two decimals, or the name of a town you search; the same coordinates to its air quality service | only if you choose a place for the weather; every half hour at most; the air only while **Show the air quality** is ticked ([The weather and the air](weather.md#what-leaves-your-device)) |
| OpenStreetMap's geocoder (Nominatim), or the map's search service you chose instead (Contacts settings: another address, or None, which stops it); when it finds nothing, the Base Adresse Nationale (your region France), then Photon (komoot) | your contacts' postal addresses, once each, nothing else | only after you choose **Place them**; never while the map's search service is None, nor the day it asked Sioul to wait |
| The same | an event's place, once, nothing else | only when you press **Map** in its card, and only when the event has no point of its own and the place was never looked up |
| OpenStreetMap's Nominatim (or the map's search service you chose instead) | what and where (a town) you typed in **Look for a place**, once, with Sioul's name and version and the window's language; for a card made so, OpenStreetMap's reference of that place alone | only when you press **Search**, a place's last line **Look for "…" among shops**, or **Look them up again…** on such a card; the same question answered from the day's kept answers; an AI agent at most 30 a day |
| OpenStreetMap's map images, or those you chose | which part of the map is shown, asked by Sioul itself with its name and version | while the map is open |
| The administration's directory (service-public.gouv.fr), for an office in France, and OpenStreetMap's Nominatim (or the map's search service you chose instead) | an office's name and where it is, as the dialog shows them, once each, with Sioul's name and version, and the window's language to the map; never a person's name | only when you press **Look up** in **Look them up…** on its card, offered only on a card that says it is an organisation's or already holds opening hours |
| The Base Adresse Nationale (France), or Photon (komoot) elsewhere | what you type in an event's place, three characters at least, never its title | as you type a place, after a pause, while **Suggest addresses as you type** is on (the Agenda's ⚙) |
| The maps app or page you open | an event's place, and its point when known | only when you press **Directions** |
| Your guests | an invitation to a meeting you organise: its title, times, place, notes and who else is invited, never your time around it, its costs, your reminder, what ties it to your messages, notes and projects, nor who takes a child's event; later its changes, or its cancellation | when you save it with guests, move it, give it a status, or delete it or one time of it: for a meeting made in Sioul, by you, from your drafts; for one made elsewhere, by your calendar's server when it schedules meetings itself, else by you ([Agenda](agenda.md#inviting-people)) |
| Your calendar server | a question: whether it schedules meetings itself, and by which addresses it knows you | once a day, during a sync |
| Your calendar server, or Google, and through it those you share with | an agenda you share, with whom; of an availability, your busy times alone, never what fills them; your working hours, to a Nextcloud | only once you share an agenda or an availability (Agenda ⚙), until you stop; your working hours only while **Send my working hours** is on ([Agenda](agenda.md#your-availability)) |
| Their domain's Web Key Directory, then keys.openpgp.org | the addresses you write to | only when you choose **Look for their keys** |
| The address written on your security key, your domain's key directory, then keys.openpgp.org | your security key's fingerprint; to your domain's key directory, your addresses | only when you choose **Look for it** or **Look for a newer version** |
| keys.openpgp.org | your public key, with the addresses it names; keys.openpgp.org then mails each of them a link to confirm | only when you choose **Send it to keys.openpgp.org** |
| Each site you pin | a request for its own icon | about once a week |
| The address of each calendar you subscribe to; for France's ready-made holidays, Etalab's files (on GitHub Pages) and the Ministry of Education's open data (on Opendatasoft); for the United Kingdom's, GOV.UK | a request for the calendar's file, with nothing of yours | once you subscribe to it (Agenda ⚙): then when Sioul opens and every three hours on a computer, a few times a day on a phone; a calendar of holidays once a day |
| The server a contact's card names for its photo | a request for the picture, with nothing of yours | only when you press **Load the photo** on that card, once |
| Gravatar | the SHA-256 hash of a sender's address | once a week at most for each sender, while a list of mail shows it; never for spam, forged or hostile mail, nor Junk or Trash ([Mail](mail.md)) |
| The servers a message's pictures come from | a request for each picture, over an encrypted connection, with no cookie; that server learns your network address and when you opened the message | only when you press **Load them**, for a verified sender you chose **Always for this sender** for, or as **Pictures inside messages** says; never on their own for forged, spam or hostile mail, nor in Junk or Trash ([Mail](mail.md#reading)) |
| A sender's company's site; when it gives none, the site its home leads to, then for a verified sender the site its message's links point to most | a request for its icon, with nothing of your mail | once a week at most for each site, on the same terms |
| Anthropic | the subject and the first 4,000 characters of the text of each message in an address you protect, codes and account numbers masked | only with **Let the AI read it first**, and your own key |
| The AI agent you connect, and its provider | what it reads | only if you connect one ([Using an AI agent](ai-agent.md)) |
| Anthropic or OpenAI, for the assistant | what you write to it and what it reads in Sioul to answer, codes and passwords masked | only once you give a key and write to it; nothing with a local model ([The assistant](assistant.md)) |
| data.gouv.fr, the ANSM's open data | a request for France's list of medicines, with nothing of yours | once a month while Health is on; on a phone only on Wi-Fi ([Health](health.md#a-medicine-s-box)) |
| The ANSM | a request for its recalls of batches, with nothing of yours | while Health is on, to check your medicines' batches on your device |
| The host of a voice's or an engine's files | a request for that file | only when you press **Download** in Settings ▸ Voice ([Voice](voice.md#set-it-up)) |
| GitHub, through its extension | your token; searches for your issues and pull requests | only if you enable the GitHub extension |
| Your Bitwarden server, and its own security-key page when your key is your second step | your login, to open your vault | when you unlock your vault |
| Your Nextcloud (Murena's included) | the sharing folder's sealed files; to join through its sign-in, the questions of its login flow, then the app password it gave, given back when you cancel or stop sharing | only if Sioul keeps that folder in step itself, or fetches it from there as a backup; when you choose **Sign in to Murena** or **Sign in to another Nextcloud** |
| ClamAV's update servers | a request for virus signatures | once a day, only when your system keeps none of its own |
| Open Food Facts and its sister bases (beauty, pet food, other products) | a product's barcode number (EAN), with Sioul's name and version; they see this device's network address | only when you press **Look it up** on a supply, or **Use it** on a scanned code Sioul does not know yet; never a medicine's code, a shop's own or a book's ([Supplies](supplies.md#look-it-up)) |

Sioul has no analytics, no advertising and no update checks, and sends no crash reports: the report it leaves on your device when it stops on an error goes nowhere unless you copy it yourself.

### The connection log {#the-connection-log}

Each device keeps a log of every connection Sioul itself makes, so that you can see what left it, when, and how it went: mail fetched and sent, calendars and contacts, the sharing, extensions, the weather, maps, a sign-in, the medicines' list, the assistant's requests.

- **To read it**, click the status line's sentence, or **Mail fetched at…**, the tip of **Refresh everything**: its last 20 lines open, newest first. Lines that differ only by their time and sizes fold into one ("60 × PROPFIND murena.io, sharing, nothing new, 12:00–12:59, 1.1 MB"); a failure always has a line of its own.
- **A line says** when, what asked (your press, a round, an AI agent, a rule), the feature and its account, the host, what it carries in words ("the sealed files of the sharing", "the words typed in the place"), the bytes sent and received, how long it took, and how it ended, with the kind of error. A request Sioul refused before it left is a line too, saying why nothing left. The assistant's requests add the provider, the model, the tokens and the cost, never the words.
- **A line per round** for the regular ones (a step of the sharing, a round of the calendars, a session with your mail server, the checks of the senders of mail received), its requests counted by kind ("PROPFIND ×1, GET ×3, PUT ×2"); a line per request for the rest.
- **Never in it**: a password, a token, a key, a header's value, a cookie, the words of a message, nor the path or the query of an address; the host alone, so that a secret address (a subscribed calendar's, a list's unsubscribe address, a picture's) never shows whole.
- **Sign-in pages** Sioul opens itself, in its own window or in your browser: each page opened, its host, its load, and where it returned; nothing the page loads itself. **The Sites** stay out: there Sioul is a browser, and any browser's developer tools show what a site sends; a file a site offers on a phone stays the site's. **Capture the whole website**, for a bookmark, writes a line per page Sioul opens itself. **A map** shown is one line, its tiles' host and zoom, never the place. The links you open in your browser are not written. The domains asked of DNS to check the senders of your mail are in the line's detail; the window shows their number.
- **Kept on this device only**, in its store, never shared: 4 MB and the file before it, about a week of steady use (1 MB on a phone).
- **From the command line**, `sioul connections`; an AI agent reads it with `connections`, as Settings ▸ AI agents lets it.

## What Sioul cannot protect {#what-sioul-cannot-protect}

Saying where protection stops is part of it:

- **Your mailbox stays at your provider.** Sioul is a mail program: your mail, calendars, tasks and contacts stay on your providers' servers, and what those servers can read depends on them. Only the mail you encrypt with OpenPGP is unreadable to them, its subject aside. Choose a provider you trust.
- **Patients' data and the law.** For a health professional, where you work the law may ask that whoever keeps your patients' data on their servers be certified for it, even when Sioul seals them: in France it does. Sioul cannot be certified itself; it can send all it keeps off your devices to a host that is ([Health data and a certified host](health-data.md)).
- **Your device is protected by your system.** On a computer, Sioul seals its own files on the disk; your notes, papers and letters stay plain files, so that you and other programs can read them, and your system's disk encryption and your session's password keep others out of them. On a phone, Sioul's files are in its private storage, which other apps cannot open, and sealed there too if you turn it on.
- **What a disk keeps of a file replaced.** Until 19 October 2026, answering an encrypted message kept its decrypted text with the draft, on each device the draft reached. Sioul now encrypts those copies again and overwrites each old copy it replaces itself; the earlier copies the sharing replaced on your other devices are freed as any deleted file is, without being overwritten. SSDs, phones and some filesystems (Btrfs, APFS) keep the old blocks until they are reused, and backups keep what they saved: your system's disk encryption is what makes those unreadable ([Your data stays yours](#what-stays-on-your-computer)). The folder between your devices and its server keep the old copies too, sealed with your sharing's key, until Sioul takes their files out of the folder and the server forgets them (its file versions, its trash): anyone holding your sharing's passphrase could open them meanwhile.
- **Attachments, crashes and swap.** An attachment you open is written to Sioul's cache for the program that opens it, decrypted when its message was encrypted; Sioul overwrites it when it goes: at once when you save it, the next day when a program opened it. A crash leaves no copy of Sioul's memory on the disk, where your system would keep one (`SIOUL_CORE_DUMP=1` allows one, to debug it). Your system may still write memory to its swap, or all of it when a laptop hibernates: your disk encryption covers that when the swap is on the encrypted disk, as encrypted installs set it up ([Technical details](../dev/client.md#what-a-disk-keeps)).
- **The folder between your devices tells a little.** Its server sees which device wrote, when and how much ([details](sharing.md#what-it-protects-and-what-it-cannot-hide)).
- **Android has fewer protections.** There is no antivirus Sioul can call to check attachments, sites get no security key or passkey inside Sioul, what Sioul keeps is sealed on a phone only once you choose it, the doses' alarms, the wake-up list and the call screening's table staying outside, and a security key serves your encrypted mail alone, not your Bitwarden vault.
- **Look-alike domains are not caught**, only borrowed names, of about three hundred brands and public services of nearly forty countries, to which you can add your own in **Settings ▸ Words**, under **Borrowed names**.
- **An AI agent you connect reads what you open to it** on that device (the projects and the people you open, and things in no project only if you open them), never passwords, codes, account numbers, medicines and doses, and the company behind it receives what it reads. It cannot send mail or texts, make payments or issue invoices; any changes or deletions of your events, tasks or financial records need your request and can be undone.
- **The AI reading of a protected address sends each message's start to Anthropic**: its subject and first 4,000 characters, codes, sign-in links and account and card numbers masked, the rest of its words as they are.
- **Some protections are not yet tried on real hardware**: the antivirus on Windows; security keys in the sites and for your Bitwarden vault on Windows and macOS (tried with a real key, a YubiKey 5, on Linux); your OpenPGP key on a security key on Windows, on macOS and on Android (it was tried with a real key on Linux; on Android, against a stand-in card) ([For technical readers](#for-technical-readers)).
- **The Windows and macOS packages are not signed yet**: your system warns the first time ([Install](install.md)).

## This website {#this-website}

This website has no analytics, no advertising and no cookies, and loads nothing from other sites. It is hosted by GitHub Pages, which keeps its own server logs, under [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

## Reporting a problem {#reporting-a-problem}

A security problem: report it privately through GitHub's form, [Report a vulnerability](https://github.com/aurelienpierre/sioul/security/advisories/new), never in a public issue. Anything else that worries you: [GitHub issues](https://github.com/aurelienpierre/sioul/issues).

## Compared with other apps {#compared-with-other-apps}

As of October 2026, from each app's own documentation.

✓ documented · partly, with a note · ✗ not found in the app's own documentation (for Sioul: not built) · ? not confirmed · — not applicable.

Each column is a whole set of tools: Thunderbird with Firefox and its password manager; Google, Gmail and Workspace with Chrome and Google Password Manager; Microsoft, Outlook and Microsoft 365 with Edge and Defender for Office 365; Proton, its Mail, Calendar, Drive and Pass with Bridge; Nextcloud, Nextcloud Hub with Mail and Calendar. The mail programs alone are compared on [the Mail page](mail.md#compared-with-other-apps).

=== "Everyday"

    | | Sioul | Thunderbird | Google | Microsoft | Proton | Nextcloud |
    |---|---|---|---|---|---|---|
    | No telemetry by default | ✓ | ✗¹ | ✗² | ✗³ | ✗⁴ | partly⁵ |
    | Each sender's authentication checked and shown | ✓⁶ | ✗⁷ | partly⁸ | partly⁹ | partly¹⁰ | ✗ |
    | Borrowed names and look-alike domains caught | partly¹¹ | ✗¹² | partly¹³ | partly¹⁴ | partly¹⁵ | partly¹⁶ |
    | Remote content blocked by default | ✓¹⁷ | ✓ | partly¹⁸ | partly¹⁹ | partly²⁰ | ✓ |
    | Attachments checked for malware | ✓²¹ | partly²² | ✓²³ | ✓²⁴ | partly²⁵ | partly²⁶ |
    | What syncs between your devices is end-to-end encrypted | partly²⁷ | partly²⁸ | partly²⁹ | partly³⁰ | ✓³¹ | partly³² |
    | Where your data lives | your devices³³ | your computer³⁴ | Google | Microsoft³⁵ | Proton³⁶ | your server³⁷ |
    | Open source | ✓ | ✓ | ✗³⁸ | ✗ | partly³⁹ | ✓ |

    1. Thunderbird and Firefox send technical and interaction data until you turn it off.
    2. Google collects activity, device information and crash reports, as its privacy policy says.
    3. Microsoft 365 sends optional diagnostic data until an administrator changes it, and required service data always.
    4. Proton Mail, Drive, Calendar and Bridge share usage diagnostics until you turn them off.
    5. A Nextcloud server checks for updates by default, sending its version; the usage survey is a separate app.
    6. Sioul checks SPF, DKIM, DMARC, ARC and reverse DNS itself, as each message arrives. On each open message, a shield says how far its origin is proven: the server, the domain, or the author's own key; a check that failed says "Not confirmed", and forged mail is set aside as usurped.
    7. Thunderbird: only through an add-on.
    8. Gmail: a question mark on mail that is not authenticated; "Mailed by" and "Signed by" in a message's details, on a computer and on Android.
    9. Outlook: a "?" when it cannot verify the sender, and "via" when the real sender differs.
    10. Proton Mail: a warning on mail that fails its domain's checks; nothing is said when it passes.
    11. Sioul: the names of about three hundred brands and public services of nearly forty countries, of your mail host and of your own domains, even written with look-alike letters; look-alike domains are not caught.
    12. Thunderbird flags deceptive links, not borrowed names.
    13. In Workspace, set by the administrator: domains that look like the company's, and its people's names; in Gmail, a look-alike of a known sender's address is one reason for spam.
    14. In Defender for Office 365, for the people and domains an administrator lists.
    15. Proton Mail: PhishGuard flags potentially spoofed addresses; link confirmation warns of look-alike letters in links.
    16. Nextcloud Mail: a sender whose address differs from the one in your address book, a Reply-To that differs, a link that leads elsewhere than its text.
    17. Sioul: a message's pictures from the network wait until you ask, for that message or for a verified sender; a setting loads them always, or never. Pictures marked tiny or hidden never load, and nothing else in a message loads.
    18. Gmail: shown at once, through Google's servers, which hide your device and location; a setting makes it ask first.
    19. Classic Outlook blocks pictures by default; Outlook.com loads them through Microsoft's proxy.
    20. Proton Mail: trackers removed and images loaded through Proton's proxy, shown at once.
    21. By your system's antivirus (ClamAV, Microsoft Defender) before an attachment opens; programs never open. Not on Android.
    22. Thunderbird lets your system's antivirus quarantine new messages; it has no scanner of its own.
    23. Executable files blocked and attachments scanned; a sandbox in Business Standard and above.
    24. On by default for every mailbox; detonation in Defender for Office 365.
    25. Proton Mail: on its servers, for mail that is not end-to-end encrypted; Proton Drive checks files against a list of known malicious ones.
    26. Files uploaded to Nextcloud, with its antivirus app; not mail attachments.
    27. What Sioul's sharing carries between your devices, with no server of Sioul's. Not sealed: the notes, papers and letters that you have Sioul keep as plain files on your Nextcloud, and your mail, calendars, tasks and contacts, which travel through your own providers, as with any mail program.
    28. Firefox Sync is end to end; Thunderbird has no sync of its own.
    29. Not Gmail or Drive; client-side encryption in Enterprise Plus, Education Standard and Plus, Frontline Plus; passwords once on-device encryption is set up.
    30. Microsoft holds the keys, except with Double Key Encryption (Microsoft 365 E5); Edge encrypts passwords before syncing them.
    31. Mail, calendar, Drive and Pass; subjects and addresses are not end to end.
    32. Chosen empty folders, from the desktop and mobile apps; not calendars, contacts or mail.
    33. In ordinary files and open formats, Sioul's own sealed on a computer's disk, and on a phone if you turn it on; your mail, calendars, tasks and contacts also at your providers; your notes, papers and letters also on your Nextcloud when you keep them there as plain files; the sharing folder sealed, on the cloud you choose.
    34. Thunderbird's profile; your mail at your provider; Firefox Sync's data at Mozilla, encrypted.
    35. The EU Data Boundary for organisations signed up in the EU or EFTA.
    36. Proton AG, in Switzerland.
    37. Or your provider's; your mail at your mail provider.
    38. Chromium, which Chrome is built on, is open source.
    39. Its apps, independently audited; not its servers.

=== "Technical"

    | | Sioul | Thunderbird | Google | Microsoft | Proton | Nextcloud |
    |---|---|---|---|---|---|---|
    | Your mail key on a security key or smart card | partly¹ | partly² | partly³ | ?⁴ | ✗⁵ | ✗ |
    | OpenPGP built in | ✓⁶ | ✓⁷ | ✗ | ✗ | ✓ | partly⁸ |
    | Security keys and passkeys to sign in | partly⁹ | ✓¹⁰ | ✓¹¹ | ✓ | ✓¹² | ✓¹³ |
    | Password manager | ✓¹⁴ | ✓ | ✓ | ✓ | ✓¹⁵ | partly¹⁶ |
    | S/MIME | ✗ | ✓ | partly¹⁷ | ✓ | ✗ | ✓ |
    | Stored mail unreadable to the provider | partly¹⁸ | partly¹⁸ | partly¹⁹ | partly²⁰ | ✓²¹ | partly¹⁸ |

    1. Sioul: an OpenPGP card (YubiKey, Nitrokey) signs and opens, its PIN held in memory only, never written or logged; on computers, and on phones and tablets held against them (NFC) or plugged in (USB-C), where the PIN is typed for each use; tried with a real key, a YubiKey 5, on Linux (8 October 2026), on Android against a stand-in card only.
    2. Thunderbird: through GnuPG, which you install and set up yourself.
    3. Google: a PIV smart card holds the S/MIME key, with client-side encryption, on Windows, in the top Workspace editions with Assured Controls.
    4. Microsoft: a smart card for Outlook's S/MIME is not confirmed on the pages read.
    5. Proton: its key documentation mentions no smart card or security key.
    6. Sioul: with Autocrypt (keys taken from verified mail only) and the Web Key Directory.
    7. Thunderbird: keys found by WKD and keys.openpgp.org; Autocrypt in part.
    8. Nextcloud: through the Mailvelope browser extension.
    9. Sioul: security keys, and the passkeys kept on them, in the sites you keep and to open your Bitwarden vault, from the Sites page or from Accounts; on computers; built on Chromium's WebAuthn; tried with a real key, a YubiKey 5, on Linux, for a Bitwarden vault and one site, not on Windows or macOS; passkeys kept in a phone or in the system do not work on Linux and macOS.
    10. Firefox: USB keys with their PIN, and passkeys; the Mozilla account itself takes authenticator codes.
    11. Google: passkeys, security keys, and Advanced Protection.
    12. Proton: security keys as the account's second step; passkeys saved in Proton Pass.
    13. Nextcloud: WebAuthn login, and FIDO2 keys as a second step.
    14. Sioul: reads your Bitwarden vault, without ever writing to it, and fills logins and their codes.
    15. Proton Pass, with passkeys.
    16. Nextcloud: a community app in its app store.
    17. Google: in Workspace; the editions were not confirmed on the page read.
    18. Only the mail you encrypt (OpenPGP, or S/MIME where offered); the rest stays as your provider keeps it.
    19. Google: client-side encryption in some Workspace editions; not Gmail otherwise.
    20. Microsoft: S/MIME, and Double Key Encryption in Microsoft 365 E5.
    21. Proton: zero-access encryption of every stored message.

??? info "Sources"
    Mozilla's help articles were read in the Internet Archive's copies, since support.mozilla.org refused automated reading that day.

    - Thunderbird, OpenPGP and smart cards: <https://support.mozilla.org/en-US/kb/openpgp-thunderbird-howto-and-faq>, read 8 October 2026.
    - Thunderbird, remote content: <https://support.mozilla.org/en-US/kb/remote-content-in-messages>, read 8 October 2026.
    - Thunderbird, scam detection: <https://support.mozilla.org/en-US/kb/thunderbirds-scam-detection>, read 8 October 2026.
    - Thunderbird, security panel (antivirus, passwords): <https://support.mozilla.org/en-US/kb/security-panel-settings-in-thunderbird>, read 8 October 2026.
    - Firefox, Sync: <https://support.mozilla.org/en-US/kb/sync>, read 8 October 2026.
    - Firefox, password manager: <https://support.mozilla.org/en-US/kb/password-manager-remember-delete-edit-logins>, read 8 October 2026.
    - Mozilla account, two-step authentication: <https://support.mozilla.org/en-US/kb/secure-mozilla-account-two-step-authentication>, read 8 October 2026.
    - Thunderbird, privacy notice (telemetry): <https://www.mozilla.org/en-US/privacy/thunderbird/>, read 8 October 2026.
    - Firefox, privacy notice (telemetry): <https://www.mozilla.org/en-US/privacy/firefox/>, read 8 October 2026.
    - Firefox 114, release notes (FIDO2): <https://www.firefox.com/en-US/firefox/114.0/releasenotes/>, read 8 October 2026.
    - Firefox 122, release notes (passkeys): <https://www.firefox.com/en-US/firefox/122.0/releasenotes/>, read 8 October 2026.
    - Mozilla, licensing: <https://www.mozilla.org/en-US/foundation/licensing/>, read 8 October 2026.
    - Firefox Sync's server (licence): <https://github.com/mozilla-services/syncstorage-rs>, read 8 October 2026.
    - Thunderbird, downloads (platforms): <https://www.thunderbird.net/en-US/download/>, read 8 October 2026.
    - Gmail, TLS and S/MIME: <https://support.google.com/mail/answer/6330403>, read 8 October 2026.
    - Google Workspace, client-side encryption: <https://knowledge.workspace.google.com/admin/security/about-client-side-encryption>, read 8 October 2026.
    - Google Workspace, hardware key encryption: <https://knowledge.workspace.google.com/admin/security/gmail-only-set-up-and-manage-hardware-key-encryption>, read 8 October 2026.
    - Google Password Manager, on-device encryption: <https://support.google.com/accounts/answer/11350823>, read 8 October 2026.
    - Google Workspace, data regions: <https://knowledge.workspace.google.com/admin/compliance/choose-a-geographic-location-for-your-data>, read 8 October 2026.
    - Gmail, authentication shown: <https://support.google.com/mail/answer/180707> and <https://support.google.com/mail/answer/1311182>, read 8 October 2026.
    - Gmail, spam and the reasons shown: <https://support.google.com/mail/answer/1366858>, read 8 October 2026.
    - Google Workspace, impersonation and malware protection: <https://knowledge.workspace.google.com/admin/gmail/advanced/advanced-phishing-and-malware-protection>, read 8 October 2026.
    - Gmail, blocked files: <https://support.google.com/mail/answer/6590>, read 8 October 2026.
    - Google Workspace, attachment sandbox: <https://knowledge.workspace.google.com/admin/gmail/advanced/set-up-rules-to-detect-harmful-attachments>, read 8 October 2026.
    - Gmail, images: <https://support.google.com/mail/answer/145919>, read 8 October 2026.
    - Google, passkeys: <https://support.google.com/accounts/answer/13548313>, read 8 October 2026.
    - Google, Advanced Protection: <https://landing.google.com/advancedprotection/>, read 8 October 2026.
    - Google, privacy policy: <https://policies.google.com/privacy>, read 8 October 2026.
    - Chrome, crash reports: <https://support.google.com/chrome/answer/96817>, read 8 October 2026.
    - Chromium: <https://www.chromium.org/chromium-projects/>, read 8 October 2026.
    - Microsoft, anti-phishing policies (impersonation): <https://learn.microsoft.com/en-us/defender-office-365/anti-phishing-policies-about>, read 8 October 2026.
    - Microsoft, spoofing protection: <https://learn.microsoft.com/en-us/defender-office-365/anti-phishing-protection-spoofing-about>, read 8 October 2026.
    - Outlook, phishing and suspicious behaviour ("?", "via"): <https://support.microsoft.com/en-us/outlook/mail/phishing-and-suspicious-behavior-in-outlook>, read 8 October 2026.
    - Microsoft, anti-malware protection: <https://learn.microsoft.com/en-us/defender-office-365/anti-malware-protection-about>, read 8 October 2026.
    - Outlook, picture downloads: <https://support.microsoft.com/en-us/office/block-or-unblock-automatic-picture-downloads-in-email-messages-15e08854-6808-49b1-9a0a-50b81f2d617a>, read 8 October 2026.
    - Outlook.com, external image protection: <https://support.microsoft.com/en-us/office/external-image-protection-in-outlook-com-43c0c17e-8fd1-41c6-93fe-ffe54638e82b>, read 8 October 2026.
    - Exchange Online, S/MIME: <https://learn.microsoft.com/en-us/exchange/security-and-compliance/smime-exo/smime-exo>, read 8 October 2026.
    - Microsoft, Double Key Encryption: <https://learn.microsoft.com/en-us/purview/double-key-encryption>, read 8 October 2026.
    - Microsoft, EU Data Boundary: <https://learn.microsoft.com/en-us/privacy/eudb/eu-data-boundary-learn>, read 8 October 2026.
    - Microsoft, passkeys and FIDO2: <https://learn.microsoft.com/en-us/entra/identity/authentication/how-to-enable-passkey-fido2> and <https://www.microsoft.com/en-us/security/blog/2025/05/01/pushing-passkeys-forward-microsofts-latest-updates-for-simpler-safer-sign-ins/>, read 8 October 2026.
    - Edge, password manager security: <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-security-password-manager-security>, read 8 October 2026.
    - Microsoft 365 Apps, diagnostic data: <https://learn.microsoft.com/en-us/microsoft-365-apps/privacy/overview-privacy-controls>, read 8 October 2026.
    - Outlook, digital IDs: <https://support.microsoft.com/en-us/office/get-a-digital-id-0eaa0ab9-b8a2-4a7e-828b-9bded6370b7b>, read 8 October 2026.
    - Proton Mail, encryption: <https://proton.me/support/proton-mail-encryption-explained>, read 8 October 2026.
    - Proton Mail, authentication warning: <https://proton.me/support/email-has-failed-its-domains-authentication-requirements-warning>, read 8 October 2026.
    - Proton Mail, security features (PhishGuard): <https://proton.me/mail/security>, read 8 October 2026.
    - Proton Mail, homograph links: <https://proton.me/support/homograph-attacks>, read 8 October 2026.
    - Proton Mail, reporting phishing: <https://proton.me/support/report-phishing>, read 8 October 2026.
    - Proton Mail, link confirmation: <https://proton.me/support/link-confirmation>, read 8 October 2026.
    - Proton Mail, privacy policy (virus scanning): <https://proton.me/mail/privacy-policy>, read 8 October 2026.
    - Proton Drive, malware protection: <https://proton.me/support/proton-drive-malware-protection>, read 8 October 2026.
    - Proton Mail, tracker protection: <https://proton.me/support/email-tracker-protection>, read 8 October 2026.
    - Proton Mail, images: <https://proton.me/support/protonmail-images>, read 8 October 2026.
    - Proton Mail, PGP: <https://proton.me/support/how-to-use-pgp>, read 8 October 2026.
    - Proton, encryption keys: <https://proton.me/support/account/security-privacy/encryption-keys> and <https://proton.me/support/openpgp-keys-security>, read 8 October 2026.
    - Proton, security keys: <https://proton.me/support/2fa-security-key>, read 8 October 2026.
    - Proton Pass, passkeys: <https://proton.me/support/pass-use-passkeys>, read 8 October 2026.
    - Proton, usage statistics: <https://proton.me/support/share-usage-statistics>, read 8 October 2026.
    - Proton, privacy policy: <https://proton.me/legal/privacy>, read 8 October 2026.
    - Proton, open source: <https://proton.me/community/open-source>, read 8 October 2026.
    - Proton Mail, desktop app: <https://proton.me/support/mail-desktop-app>, read 8 October 2026.
    - Nextcloud, server-side encryption: <https://docs.nextcloud.com/server/latest/admin_manual/configuration_files/encryption_configuration.html>, read 8 October 2026.
    - Nextcloud, end-to-end encryption: <https://docs.nextcloud.com/server/latest/user_manual/en/files/using_e2ee.html>, read 8 October 2026.
    - Nextcloud Mail, phishing detection: <https://docs.nextcloud.com/server/latest/user_manual/en/groupware/mail.html>, read 8 October 2026.
    - Nextcloud, antivirus: <https://docs.nextcloud.com/server/latest/admin_manual/configuration_server/antivirus_configuration.html>, read 8 October 2026.
    - Nextcloud Mail, blocked images: <https://github.com/nextcloud/mail/blob/main/src/components/BlockedContentWarning.vue>, read 8 October 2026.
    - Nextcloud Mail, Mailvelope and S/MIME: <https://github.com/nextcloud/mail/blob/main/README.md>, read 8 October 2026.
    - Nextcloud, two-factor authentication and WebAuthn: <https://docs.nextcloud.com/server/latest/user_manual/en/user_2fa.html>, read 8 October 2026.
    - Nextcloud, Passwords app: <https://apps.nextcloud.com/apps/passwords>, read 8 October 2026.
    - Nextcloud, update check: <https://docs.nextcloud.com/server/latest/admin_manual/configuration_server/config_sample_php_parameters.html>, read 8 October 2026.
    - Nextcloud, usage survey: <https://github.com/nextcloud/survey_client>, read 8 October 2026.
    - Nextcloud Mail, licence: <https://github.com/nextcloud/mail/blob/main/appinfo/info.xml>, read 8 October 2026.

## For technical readers {#for-technical-readers}

- **Sender checks**: Stalwart's `mail-auth`, at arrival, through the system's resolver: SPF (RFC 7208) on the hop where the message entered your provider, DKIM (RFC 6376), DMARC (RFC 7489), ARC (RFC 8617), iprev. Results are prepended as `Authentication-Results` (RFC 8601) under an authserv-id unique to the installation (`sioul-….invalid`); a provider's own results count only under its id, learned from its mail. Verified: DMARC pass, else a valid DKIM signature of the From domain. Forged: DMARC fail, unless the domain's policy is `p=none` or a mailing list that rewrites what it relays answers for it. Not authenticated: SPF and DKIM fail, no DMARC pass, no ARC sealed by your provider or your domains; such a sender is a stranger for every rule of the Porch. More: [Mail, how a sender is checked](mail.md#how-a-sender-is-checked).
- **Borrowed names**: Unicode confusable skeletons (UTS #39), against the brands and public services of **Settings ▸ Words** (about three hundred, of nearly forty countries) and your own domains.
- **HTML**: an ammonia allow-list of text tags, tables and `<img>`; no attribute but a link's `href`, a picture's address, size and description, a table's border and a cell's spans; http, https and mailto the only schemes of a link; relative links refused; no style, no script; a picture of the network fetched only when you ask or your setting says so ([Mail shown safely](mail.md#mail-shown-safely)). A link's site is read after any `name@` put before it to mislead.
- **Attachments**: ClamAV (`clamdscan --fdpass`, else `clamscan`; signatures refreshed daily with `freshclam` when the system keeps none), or on Windows AMSI, then the attachment service (`IAttachmentExecute::Save`), neither linked at start, with Windows Security Center saying which antivirus is there; programs only saved; names cleaned of folders, and on Windows of device names and streams; the Mark of the Web (`Zone.Identifier`, ZoneId=3) and `com.apple.quarantine` on what is opened or saved.
- **The connection log**: `connections/connections.jsonl` in Sioul's state folder, one JSON line per round or request, sealed with the store where the profile is sealed, mode 0600, written by one network door per kind (HTTP, IMAP, SMTP, DNS, the window's own network, the sign-in windows); a test fails on any network client made outside these doors.
- **Transport**: rustls with *ring*, TLS 1.2 and 1.3. For IMAP, SMTP, finding a server and every HTTPS request (ureq: calendars, contacts, the sharing, sign-ins, the vault, the weather, maps, icons, extensions), the system's root certificates checked by webpki (Mozilla's when a system has none), and on Windows and macOS the system's own verifier (rustls-platform-verifier: revocation, the system's distrust). IMAP and SMTP over TLS from the first byte (RFC 8314) or STARTTLS, with no clear-text option, and a server without STARTTLS refused; every HTTP request over HTTPS only, at a redirect too. SMTP greets as `[127.0.0.1]`, so that your computer's name stays out of `Received` lines. Google: OAuth 2.0 for native apps (RFC 8252) on a random loopback port, PKCE S256 (RFC 7636), the state compared in constant time; the refresh token in the keyring, the access token in memory.
- **Sharing**: XChaCha20-Poly1305 with a random 192-bit nonce per record, each bound to its device, round, place and clock as associated data. The key comes from Argon2id (64 MiB, 3 passes, a 16-byte salt), and each device's keyring keeps the key, not the passphrase. Notes and papers are gzip-compressed and sealed in 1 MiB pieces under an HKDF-SHA-256 sub-key, named by an HMAC-SHA-256 of their content. Details: [Sharing, for technical readers](sharing.md#for-technical-readers).
- **OpenPGP**: Sequoia, pure-Rust cryptography, standard policy; RFC 9580, PGP/MIME (RFC 3156), inline read. New keys are version 4 on Curve25519 (EdDSA, ECDH), valid three years. Encrypted mail is signed inside, to every recipient and to you. Autocrypt sends your key and takes keys from verified mail only. "Look for their keys" asks the Web Key Directory, then keys.openpgp.org, over HTTPS. Tested both ways with GnuPG 2.4.
- **OpenPGP on a security key**: OpenPGP card 3.4 (YubiKey, Nitrokey) over PC/SC, in shared mode, one transaction per operation, the card reset after. Each signature is verified with the certificate before use, and a certificate is accepted only if it holds the card's own public keys. The PIN is held in memory only (Sequoia's `Password`), forgotten after 15 minutes without use, when the key is pulled out, or at close. No logger is installed, and logging is capped as each program starts, so that the card library's traces, which would include the PIN, are never written. Never the Admin PIN; nothing is written to the card. On Android, the same card over NFC (Android's IsoDep) or USB-C (CCID, its smart card interface alone): the PIN typed for each use and never kept, the screen kept from captures meanwhile, and the PIN's checks undone after each use (VERIFY reset, OpenPGP card 3.4.1 §7.2.2).
- **Sites**: Qt WebEngine's Chromium WebAuthn (FIDO2, CTAP2 over USB, passkeys on the key), with Sioul's own dialog for the account and the PIN; a profile of its own; location, local fonts and pointer lock refused; no certificate error ever accepted by Sioul.
- **Bitwarden**: Sioul's own client, read only. PBKDF2-SHA256 or Argon2id as your account says, held to Bitwarden's own bounds so that a server cannot make your password cheaper to guess; the login sends a hash, never the password; HKDF stretching, AES-256-CBC with HMAC-SHA256 (the MAC checked first, in constant time) or COSE, organisation keys through RSA-OAEP. Keys live in zeroizing memory, and the keyring keeps only the device's token. The second step can be a FIDO2 key, through Bitwarden's own security-key page; passkey login uses the WebAuthn PRF extension; one-time codes follow RFC 6238.
- **Keyring**: the Secret Service, the Windows Credential Manager, the macOS Keychain, Android's KeyStore (AES-GCM, the key never leaving the KeyStore).
- **Files**: Sioul's folders 0700, made or narrowed so as Sioul starts, and its sensitive files 0600, on Linux and macOS.
- **AI agents**: MCP over standard input and output only, so no network port is opened. Codes, sign-in links, IBANs (mod 97), card numbers (Luhn) and French social security numbers are masked; mail and notes come framed as data; each call is logged by its addresses and length, never its words. More: [Using an AI agent](ai-agent.md#for-technical-readers).
- **The shield's AI**: Claude Haiku 4.5 through Anthropic's API, with your key from the keyring; the subject and the first 4,000 characters of each message to that address, with the agents' masks; no redirect followed, so that the key goes to Anthropic alone.
- **No telemetry**: no analytics or update-check code exists, and no code sends a crash report (the crash log stays on the device: [Technical details](../dev/crash-log.md)). The only network destinations in the code are those of the table above.
- **As tested**: the antivirus on Windows (AMSI, the attachment service, the Security Center) follows Microsoft's documentation, its decisions tested on every system, and is built by the project's automatic builds, but has not yet run on Windows; the OpenPGP security key is tested against a software card, and was tried with a real key, a YubiKey 5, on Linux on 8 October 2026 (set up, renewed through GnuPG, signing and encrypting at Send, opening encrypted mail); on Android, by NFC and USB-C, it is tested against an emulated card only; security keys in sites are not yet tried with a real key; Google's sign-in is tried against stand-ins of Google only.
- **The code** is free software, under the GPL-3.0-or-later licence, so that all of this can be checked: [github.com/aurelienpierre/sioul](https://github.com/aurelienpierre/sioul). The Android package is signed with Sioul's own key; the Windows installer is not signed yet, and the macOS image is not notarised yet.
