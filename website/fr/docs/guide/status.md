---
description: Ce qui est construit dans Sioul et jusqu’où chaque partie a été essayée – fonction par fonction, si elle est dans le code en développement (main), dans la dernière version publiée (0.4.0, 10 décembre 2026), essayée avec un vrai service, un vrai appareil ou un vrai client d’IA, ou seulement contre des doublures, et ce qui n’est pas encore construit.
---

# Ce qui est construit, et jusqu’où c’est essayé {#status}

Ce guide décrit Sioul tel qu’il se développe (le code de `main`). La version que vous pouvez télécharger est **la 0.4.0, publiée le 10 décembre 2026**, sur [la page des versions](https://github.com/aurelienpierre/sioul/releases). Le jour où cette page a été vérifiée, `main` avait 20 commits que la 0.4.0 n’a pas : [Depuis la 0.4.0](#since-0-4-0) les liste. Cette page dit, pour chaque partie importante de Sioul, où elle en est :

- **Dans main** : dans le code en développement, que ce guide décrit.
- **Dans la 0.4.0** : dans la dernière version publiée. Quand la 0.4.0 a une partie sans quelque chose que ce guide décrit, la colonne dit ce qui lui manque.
- **Essayé pour de vrai** : avec un vrai service, un vrai compte, un vrai appareil ou un vrai client d’IA, et lequel.
- **Doublures seulement** : essayé seulement contre des programmes qui imitent le service, dans les tests de Sioul.
- **Inconnu** : aucun essai n’est consigné, dans un sens ni dans l’autre.

Pour un agent d’IA, **connexion essayée** veut dire que le client a lancé `sioul mcp`, listé ses outils et reçu une réponse de l’un d’eux ; **travail entier essayé** veut dire que quelqu’un s’en est servi pour lire et préparer un vrai travail, jusqu’au résultat dans la fenêtre de Sioul.

Ce que chaque partie demande à un serveur ou à un autre programme, fonction par fonction : [Fonctionne avec](compatibility.md). Ce qui est prévu, et dans quel ordre : [la feuille de route](https://sioul.aurelienpierre.com/dev/roadmap.html) (en anglais). Vérifié dans le code, les notes de version de la 0.4.0 et les relevés le 10 décembre 2026, au commit [`2458d282`](https://github.com/aurelienpierre/sioul/commit/2458d282) de `main`, 20 commits après celui de la 0.4.0 ([`b23ce0c5`](https://github.com/aurelienpierre/sioul/commit/b23ce0c5)) : ce qui a changé après peut ne pas y être encore. Comment le code est testé : [Comment Sioul est testé](testing.md).

## Depuis la 0.4.0, dans main seulement {#since-0-4-0}

Ces changements sont dans `main` et viendront avec la prochaine version ; chacun est couvert par les tests de Sioul. Seul le premier a été essayé pour de vrai, une fois, sur une version construite avant ses dernières corrections ([Les tâches, l’agenda, les contacts et les notes](#tasks-agenda)).

- **Vos autres adresses comme invités.** Une réunion peut inviter une autre de vos adresses, votre adresse de travail depuis un agenda personnel par exemple ; l’invitation reçoit sa réponse depuis l’adresse qu’elle invite, un alias compris, et la réunion montre cette réponse comme celle de n’importe qui ([L’agenda](agenda.md#inviting-your-other-addresses)).
- **D’où vient chaque agenda et chaque liste de tâches**, dit dans ses détails : votre compte et son serveur, celui de Sioul sur vos appareils, celui de quelqu’un d’autre partagé avec vous, ou laissé par un compte qui n’est plus configuré ; et quelle extension y met ses ensembles. Une liste de tâches seules se retire aussi depuis Agenda ⚙, et **N’est pas passée** ne s’affiche que sur l’agenda dont la synchronisation a échoué, avec sa raison.
- **La santé des personnes dont vous prenez soin, par un interrupteur à elle.** Sur la page d’une personne, **La santé parvient aux agents d’IA**, éteint tant que vous ne l’allumez pas, laisse ses papiers de santé et ses rendez-vous de santé parvenir aux agents à qui vous avez ouvert cette personne. Dans la 0.4.0, la santé de personne d’autre que vous ne parvient jamais à un agent ([Vos proches](contacts.md#household)).
- **Les images des courriels.** Le site de chaque expéditeur peut donner son icône, celui des inconnus compris (jamais pour les indésirables), demandée d’abord à l’hôte même de l’expéditeur, puis à son domaine principal ; dans la 0.4.0, seulement pour les expéditeurs que vous avez laissés entrer. Les lignes ne portent plus la lettre d’une adresse : leur bord gauche dit l’adresse.

## Les systèmes {#systems}

| Système | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Linux (AppImage, Flatpak) | oui | oui | utilisé chaque jour, sur un ordinateur (Fedora) | — |
| Android 9 et suivants (un APK) | oui | oui | utilisé chaque jour, sur un téléphone (Android 16) | — |
| Windows 10 et 11 | oui | oui | lancé par une personne sous Windows 10 depuis fin novembre 2026, avec les extensions Planity et Skolengo, une boîte Yahoo et Claude Desktop ; les problèmes rencontrés sont dans [les tickets sur GitHub](https://github.com/aurelienpierre/sioul/issues?q=is%3Aissue+Windows) | construit par GitHub à chaque changement, testé sur ce que chaque changement touche, tous les tests avant chaque version |
| macOS 13 et suivants | oui | oui | pas encore lancé par une personne | construit par GitHub à chaque changement, testé sur ce que chaque changement touche, tous les tests avant chaque version |
| iPhone et iPad | non | non | — | — |

Sur un téléphone, des parties de Sioul manquent ou diffèrent : les sites ne rassemblent aucune notification et n’ont ni caméra, ni micro, ni clé de sécurité, les lettres scannées ne sont pas lues, les pièces jointes ne passent par aucun antivirus, Bitwarden ne s’ouvre pas avec une clé de sécurité, et ce que Sioul garde n’est scellé sur le disque du téléphone que si vous le choisissez. Chaque limite, système par système : [Les limites selon le système](compatibility.md#platform-limits).

## Le courriel et le Porche {#mail}

| Partie | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Le courriel par IMAP et SMTP, le [Porche](porch.md), chaque expéditeur vérifié | oui | oui | une boîte chez Murena, utilisée chaque jour depuis le 4 octobre 2026 | GreenMail, un serveur de test |
| Gmail et Google Workspace (mot de passe d’application, ou connexion avec Google par une clé à vous) | oui | oui | une boîte Gmail avec un mot de passe d’application, utilisée chaque jour ; jamais connectée avec Google | la connexion avec Google |
| Outlook.com et Microsoft 365, connectés sur la page de Microsoft | oui | oui | non | sa connexion, IMAP et SMTP |
| Yahoo Mail, avec un mot de passe d’application | oui | oui | une boîte Yahoo sous Windows, en décembre 2026, jusqu’à ce que Yahoo refuse son mot de passe d’application sans en proposer de nouveau ([ticket 7](https://github.com/aurelienpierre/sioul/issues/7)) | ses serveurs et ses refus |
| Proton Mail par son Bridge | non pris en charge | — | non | non |
| [Votre propre filtre anti-spam](mail.md#your-own-spam-filter), entraîné sur un ordinateur | oui | oui | mesuré sur une vraie boîte | des courriels inventés, dans les tests |
| Le même filtre entraîné sur un téléphone ou une tablette | oui | oui | inconnu : s’il a tourné sur un téléphone n’est pas consigné | les tests |
| [Le courriel chiffré](mail.md#signing-and-encrypting) (OpenPGP) | oui | oui | GnuPG 2.4, dans les deux sens | — |
| Une clé OpenPGP sur une clé de sécurité, sur un ordinateur | oui | oui | une YubiKey 5 sous Linux (8 octobre 2026) ; pas sous Windows ni macOS | — |
| Une clé OpenPGP sur une clé de sécurité, sur un téléphone (NFC ou USB-C) | oui | oui | non | une carte de substitution |
| Les pièces jointes vérifiées par l’antivirus | oui | oui | Linux, avec et sans ClamAV ; jamais lancé sous Windows | — |
| Les [lettres papier](papers.md) lues sur leur scan (OCR) | oui, sur ordinateur | oui | Tesseract, à la main, sur une lettre en français | — |

## Les tâches, l’agenda, les contacts et les notes {#tasks-agenda}

| Partie | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [tâches](tasks.md) et le plan, avec étapes, attentes et liens, sur CalDAV | oui | oui | Murena (Nextcloud), utilisé chaque jour depuis le 4 octobre 2026 | Radicale |
| L’[agenda](agenda.md) : les événements sur CalDAV, le temps gardé autour | oui | oui | Murena (Nextcloud), utilisé chaque jour depuis le 4 octobre 2026 | Radicale |
| Un agenda abonné par son adresse (d’une école, des vacances) | oui | oui | pas encore d’adresse réelle | redirections, refus, réponses de Moodle |
| Inviter, partager un agenda et vos disponibilités, les événements d’un enfant | oui | oui, sans inviter vos autres adresses | une réunion depuis un agenda Nextcloud (Murena) vers trois adresses chez deux autres fournisseurs (10 décembre 2026) : le serveur a prévenu chaque invité, chaque invitation est arrivée dans une boîte de réception et s’est affichée dans Sioul comme une invitation, et chaque réponse est partie de l’adresse de son invité ; le retour des réponses dans la copie de l’organisateur n’a pas été vérifié. Partager un agenda et vos disponibilités : non | des doublures de serveurs |
| Les agendas d’un coup d’œil, dans un tableau | oui | oui, sans dire d’où vient chacun | utilisé sur un ordinateur (décembre 2026) | — |
| Les agendas, contacts et Google Tasks de Google | oui | oui | non | l’API Calendar de Google et Google Tasks |
| Les [contacts](contacts.md) sur CardDAV, et la carte | oui | oui | Murena (Nextcloud), utilisé chaque jour | Radicale |
| Les [notes](notes.md), à côté d’Obsidian et de Nextcloud Notes | oui | oui | utilisées chaque jour sur un ordinateur et un téléphone | des fichiers écrits comme chaque programme les écrit |
| La liste à cocher d’une note, cochée pendant la lecture | oui | noui | inconnu | — |

## Votre temps, vos appareils, votre attention {#attention}

| Partie | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [heures](hours.md) : travail, démarches, loisirs, repas, sommeil | oui | oui | utilisées chaque jour | — |
| [Ce qui vous joint](notifications.md), dit en phrases, avec une liste d’exceptions | oui | oui | inconnu | — |
| [Ne pas déranger](notifications.md#do-not-disturb-on-every-device) sur tous les appareils | oui | oui | d’un ordinateur vers un téléphone Android (7 et 8 octobre 2026) | — |
| Ne pas déranger selon ses raisons, et les séries mises en pause pendant les vacances, tenus comme des règles, pareils sur chaque appareil | oui | oui | inconnu | les tests |
| [Temps libre et Pause](pauses.md) | oui | oui | inconnu ; la tuile Pause du téléphone jamais essayée | — |
| Les [appels](calls.md) filtrés sur un téléphone Android | oui | oui | pas encore sur un téléphone | des vérifications Java sur un ordinateur |
| Les notifications des autres applications retenues sur un téléphone Android | oui | oui | sur un téléphone (8 octobre 2026) | — |
| Les [SMS](texts.md) lus sur un ordinateur | oui | oui | inconnu | — |
| Un SMS répondu ou un MMS envoyé depuis un ordinateur, par le téléphone | oui | oui | jamais | — |
| Un réveil qui ne sonne que sur un appareil | oui | noui | inconnu | — |
| Le [partage entre vos appareils](sharing.md), par un dossier que votre application de synchronisation porte | oui | oui | entre un ordinateur et un téléphone, chaque jour ; eDrive de Murena sur un téléphone | un simulateur d’applications de synchronisation |
| Le partage tenu à jour avec un Nextcloud par Sioul lui-même | oui | oui | pas sur un vrai serveur | les tests |
| Ce que Sioul garde sur un ordinateur, scellé sur son disque | oui | noui | utilisé chaque jour sur un ordinateur Linux depuis le 28 novembre 2026 | — |
| La même chose sur un téléphone ou une tablette, si vous le choisissez | oui | noui | pas encore utilisé sur un téléphone | un banc d’essai à la façon d’un téléphone, dans les tests |

## L’argent, le travail et les papiers {#money}

| Partie | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [budgets](budgets.md), les comptes bancaires et les exports de votre banque | oui | oui | inconnu | les tests |
| Les [projets, le temps et les factures](time.md), avec Factur-X | oui | oui | inconnu | les factures de chaque pays vérifiées par un validateur extérieur (Mustang) dans les tests |
| Les clients comme choses à part entière, scellés sur le disque d’un ordinateur | oui | noui | inconnu | — |
| Les [papiers](papers.md), et leurs renouvellements | oui | oui | inconnu | — |
| Les [stocks](supplies.md), et les tâches faites à partir des courriels d’une boutique | oui | oui | inconnu | — |
| Les lots d’un stock (chaque lot ou boîte arrivé), son code lu dans une image ou par l’appareil photo d’un téléphone | oui | noui | inconnu | les tests |

## Les règles {#rules}

| Partie | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [règles](rules.md) : un seul tableau de « quand ceci arrive, faire cela », qui partent des courriels, des appels, des SMS, des tâches, des rendez-vous, des notes, des contacts, des papiers, des lettres, des contrats, des sites, des mouvements d’argent, des factures, des stocks, de l’horloge, des signets et des projets | oui | oui (dans la 0.1.0, chaque endroit avait les siennes) | inconnu : les règles de la 0.4.0 tournent sur un ordinateur Linux depuis le 10 décembre 2026, sans essai consigné | les tests |
| [Les règles qui agissent sur un courriel sur son serveur](rules.md#on-the-server) : déplacer, archiver, indésirable, marquer lu, drapeau, mot-clé, corbeille | oui | oui | aucun essai consigné ; sur cet ordinateur, les filtres de Courriels restent des filtres tant que chaque appareil qui partage les règles n’a pas la 0.4.0 | les tests |
| [Une réponse automatique](rules.md#on-the-server) (RFC 3834), éteinte tant que vous ne l’allumez pas | oui | oui | non | les tests |
| Les règles d’un agent d’IA : enregistrées éteintes, dans les projets ouverts aux agents, sans jamais changer ce qui vous joint | oui | oui | non | les tests du serveur MCP |

## Les sites, les connexions et les agents {#sites}

| Partie | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [sites](sites.md) sur un ordinateur, connectés une fois | oui | oui | l’application web de Proton Mail, utilisée | une page de test qui garde sa connexion |
| Les appels et les clés de sécurité dans les sites | oui | oui | non | le partage d’écran, sur une page de test |
| Les sites sur un téléphone, dans un écran de Sioul ou dans votre navigateur | oui | oui | inconnu | — |
| Les identifiants de Bitwarden, sur un ordinateur | oui | oui | un vrai coffre, utilisé chaque jour (6 octobre 2026) | les valeurs de test de Bitwarden |
| Bitwarden ouvert avec une clé de sécurité sur un téléphone | non | non | — | — |
| Les [signets](bookmarks.md), pages et listes capturées, sur un ordinateur | oui | noui | inconnu | les tests |
| [Un agent d’IA](ai-agent.md) (`sioul mcp`) dans Claude Code, sous Linux | oui | oui | connexion essayée (10 novembre 2026) ; travail entier : utilisé chaque jour depuis, sur un ordinateur Linux. Qu’un projet fermé ne laisse rien dans aucune réponse, et que les codes et les numéros de compte restent masqués, n’a jamais été vérifié par un essai sur de vraies données | les tests du serveur MCP |
| Le même dans Claude Desktop sous Windows | oui | oui | connexion essayée (8 décembre 2026 : ses outils listés, un outil de lecture a répondu). Une séance qui configurait Sioul par lui a trouvé des réglages qu’un agent ne pouvait pas changer ([ticket 3](https://github.com/aurelienpierre/sioul/issues/3), outils ajoutés dans la 0.2.6) ; travail entier depuis : pas essayé | — |
| Le même dans Claude Desktop sous macOS, ou un autre client MCP | oui | oui | pas essayé | — |
| Les tickets et les pull requests de [GitHub](for-developers.md) comme tâches, par son extension | oui | oui | pas avec GitHub lui-même ; l’extension pas encore proposée dans la liste | un GitHub en mémoire, avec le vrai fichier de l’extension |

## Les extensions {#extensions}

Les extensions sont indépendantes et non officielles : ni Planity ni aucune plateforme scolaire ne les font, ne les approuvent ni ne les prennent en charge, et un changement du côté du service peut en arrêter une. [Les extensions](settings.md#extensions)

| Partie | Dans main | Dans la 0.4.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les extensions, offertes par une liste reconnue à sa provenance, le dépôt des extensions sur GitHub (signée à la main jusqu’en décembre 2026) | oui | oui | la liste signée lue et vérifiée, sur un ordinateur et un téléphone ; la liste reconnue à sa provenance : inconnu | la provenance, les redirections, les empreintes et les numéros, face à un web simulé |
| Les rendez-vous et les clients de Planity (Planity 0.2.5) | oui | oui | un vrai compte Planity Pro, sous Linux, Windows et Android, chaque jour depuis le 26 novembre 2026 ; Planity 0.2.5 sur le téléphone depuis le 8 décembre 2026 | des réponses enregistrées |
| Un rendez-vous Planity lié à la fiche de sa cliente ou de son client | oui | noui | inconnu | — |
| L’emploi du temps Skolengo (depuis Skolengo 0.1.0) | oui | oui | une vraie plateforme scolaire, sous Android et Windows, décembre 2026, sans problème signalé | des réponses enregistrées |
| L’année scolaire entière de Skolengo et ses vacances, événements annulés gardés (Skolengo 0.2.0) | oui | oui | inconnu | des réponses enregistrées, et les vraies réponses du ministère pour deux académies |

## Pas construit {#not-built}

Parmi ce qu’on demande le plus, pas encore dans main : les devis, les relevés bancaires lus dans leurs PDF, la conversion des devises, les états comptables français, les factures électroniques envoyées par une plateforme agréée (nécessaires en France avant septembre 2027), l’envoi différé d’un courriel, l’export de fichiers `.ics`, le changement du titre ou du lieu d’une seule occurrence d’un événement répété, la photo d’un contact changée dans Sioul, les agendas et les contacts de Microsoft, le classement de la page d’un site dans un projet, une tâche découpée en étapes par l’IA, le compagnon d’IA, l’iPhone et l’iPad. Chacun avec ses raisons : [la feuille de route](https://sioul.aurelienpierre.com/dev/roadmap.html) (en anglais).
