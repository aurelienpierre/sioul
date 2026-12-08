
# Ce qui est construit, et jusqu’où c’est essayé {#status}

Ce guide décrit Sioul tel qu’il se développe (le code de `main`). La version que vous pouvez télécharger est plus ancienne : **la 0.1.0, publiée le 23 novembre 2026**, sur [la page des versions](https://github.com/aurelienpierre/sioul/releases). Cette page dit, pour chaque partie importante de Sioul, où elle en est :

- **Dans main** : dans le code en développement, que ce guide décrit.
- **Dans la 0.1.0** : dans la dernière version publiée. « Forme antérieure » veut dire que la 0.1.0 a cette partie, mais pas telle que ce guide la décrit.
- **Essayé pour de vrai** : avec un vrai service, un vrai compte ou un vrai appareil, et lequel.
- **Doublures seulement** : essayé seulement contre des programmes qui imitent le service, dans les tests de Sioul.
- **Inconnu** : aucun essai n’est consigné, dans un sens ni dans l’autre.

Ce que chaque partie demande à un serveur ou à un autre programme, fonction par fonction : [Fonctionne avec](compatibility.md). Ce qui est prévu, et dans quel ordre : [la feuille de route](https://sioul.aurelienpierre.com/dev/roadmap.html) (en anglais). Vérifié dans le code et les relevés le 5 décembre 2026, au commit [`86ef1ac6`](https://github.com/aurelienpierre/sioul/commit/86ef1ac65167) de `main` : ce qui a changé après peut ne pas y être encore. Comment le code est testé : [Comment Sioul est testé](testing.md).

## Les systèmes {#systems}

| Système | Dans main | Dans la 0.1.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Linux (AppImage, Flatpak) | oui | oui | utilisé chaque jour, sur un ordinateur (Fedora) | — |
| Android 9 et suivants (un APK) | oui | oui | utilisé chaque jour, sur un téléphone (Android 16) | — |
| Windows 10 et 11 | oui | oui | lancé par une personne depuis fin novembre 2026, avec les extensions Planity et Skolengo | construit et testé par GitHub à chaque changement |
| macOS 13 et suivants | oui | oui | pas encore lancé par une personne | construit et testé par GitHub à chaque changement |
| iPhone et iPad | non | non | — | — |

Sur un téléphone, des parties de Sioul manquent ou diffèrent : les sites ne rassemblent aucune notification et n’ont ni caméra, ni micro, ni clé de sécurité, les lettres scannées ne sont pas lues, les pièces jointes ne passent par aucun antivirus, Bitwarden ne s’ouvre pas avec une clé de sécurité, et ce que Sioul garde n’est scellé sur le disque du téléphone que si vous le choisissez. Chaque limite, système par système : [Les limites selon le système](compatibility.md#platform-limits).

## Le courriel et le Porche {#mail}

| Partie | Dans main | Dans la 0.1.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Le courriel par IMAP et SMTP, le [Porche](porch.md), chaque expéditeur vérifié | oui | oui | une boîte chez Murena, utilisée chaque jour depuis le 4 octobre 2026 | GreenMail, un serveur de test |
| Gmail et Google Workspace (mot de passe d’application, ou connexion avec Google par une clé à vous) | oui | oui | le serveur de Gmail joint à la main ; pas de connexion avec Google | la connexion avec Google |
| Outlook.com et Microsoft 365, connectés sur la page de Microsoft | oui | oui | non | sa connexion, IMAP et SMTP |
| Yahoo Mail, avec un mot de passe d’application | oui | oui | non | ses serveurs et ses refus |
| Proton Mail par son Bridge | non pris en charge | — | non | non |
| [Votre propre filtre anti-spam](mail.md#your-own-spam-filter), entraîné sur un ordinateur | oui | oui | mesuré sur une vraie boîte | des courriels inventés, dans les tests |
| Le même filtre entraîné sur un téléphone ou une tablette | oui | oui | inconnu : s’il a tourné sur un téléphone n’est pas consigné | les tests |
| [Le courriel chiffré](mail.md#signing-and-encrypting) (OpenPGP) | oui | oui | GnuPG 2.4, dans les deux sens | — |
| Une clé OpenPGP sur une clé de sécurité, sur un ordinateur | oui | oui | une YubiKey 5 sous Linux (8 octobre 2026) ; pas sous Windows ni macOS | — |
| Une clé OpenPGP sur une clé de sécurité, sur un téléphone (NFC ou USB-C) | oui | oui | non | une carte de substitution |
| Les pièces jointes vérifiées par l’antivirus | oui | oui | Linux, avec et sans ClamAV ; jamais lancé sous Windows | — |
| Les [lettres papier](papers.md) lues sur leur scan (OCR) | oui, sur ordinateur | oui | Tesseract, à la main, sur une lettre en français | — |

## Les tâches, l’agenda, les contacts et les notes {#tasks-agenda}

| Partie | Dans main | Dans la 0.1.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [tâches](tasks.md) et le plan, avec étapes, attentes et liens, sur CalDAV | oui | oui | Murena (Nextcloud), utilisé chaque jour depuis le 4 octobre 2026 | Radicale |
| L’[agenda](agenda.md) : les événements sur CalDAV, le temps gardé autour | oui | oui | Murena (Nextcloud), utilisé chaque jour depuis le 4 octobre 2026 | Radicale |
| Un agenda abonné par son adresse (d’une école, des vacances) | oui | oui | pas encore d’adresse réelle | redirections, refus, réponses de Moodle |
| Inviter, partager un agenda et vos disponibilités, les événements d’un enfant | oui | oui, sous une forme antérieure | non | des doublures de serveurs |
| Les agendas d’un coup d’œil, dans un tableau | oui | non | inconnu | — |
| Les agendas, contacts et Google Tasks de Google | oui | oui | non | l’API Calendar de Google et Google Tasks |
| Les [contacts](contacts.md) sur CardDAV, et la carte | oui | oui | Murena (Nextcloud), utilisé chaque jour | Radicale |
| Les [notes](notes.md), à côté d’Obsidian et de Nextcloud Notes | oui | oui | utilisées chaque jour sur un ordinateur et un téléphone | des fichiers écrits comme chaque programme les écrit |
| La liste à cocher d’une note, cochée pendant la lecture | oui | non | inconnu | — |

## Votre temps, vos appareils, votre attention {#attention}

| Partie | Dans main | Dans la 0.1.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [heures](hours.md) : travail, démarches, loisirs, repas, sommeil | oui | oui | utilisées chaque jour | — |
| [Ce qui vous joint](notifications.md), dit en phrases, avec une liste d’exceptions | oui | oui, sous une forme antérieure | inconnu | — |
| [Ne pas déranger](notifications.md#do-not-disturb-on-every-device) sur tous les appareils | oui | oui | d’un ordinateur vers un téléphone Android (7 et 8 octobre 2026) | — |
| [Temps libre et Pause](pauses.md) | oui | oui | inconnu ; la tuile Pause du téléphone jamais essayée | — |
| Les [appels](calls.md) filtrés sur un téléphone Android | oui | oui | pas encore sur un téléphone | des vérifications Java sur un ordinateur |
| Les notifications des autres applications retenues sur un téléphone Android | oui | oui | sur un téléphone (8 octobre 2026) | — |
| Les [SMS](texts.md) lus sur un ordinateur | oui | oui | inconnu | — |
| Un SMS répondu ou un MMS envoyé depuis un ordinateur, par le téléphone | oui | oui | jamais | — |
| Un réveil qui ne sonne que sur un appareil | oui | non | inconnu | — |
| Le [partage entre vos appareils](sharing.md), par un dossier que votre application de synchronisation porte | oui | oui | entre un ordinateur et un téléphone, chaque jour ; eDrive de Murena sur un téléphone | un simulateur d’applications de synchronisation |
| Le partage tenu à jour avec un Nextcloud par Sioul lui-même | oui | oui | pas sur un vrai serveur | les tests |
| Ce que Sioul garde sur un ordinateur, scellé sur son disque | oui | non | utilisé chaque jour sur un ordinateur Linux depuis le 28 novembre 2026 | — |
| La même chose sur un téléphone ou une tablette, si vous le choisissez | oui | non | pas encore utilisé sur un téléphone | un banc d’essai à la façon d’un téléphone, dans les tests |

## L’argent, le travail et les papiers {#money}

| Partie | Dans main | Dans la 0.1.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [budgets](budgets.md), les comptes bancaires et les exports de votre banque | oui | oui | inconnu | les tests |
| Les [projets, le temps et les factures](time.md), avec Factur-X | oui | oui | inconnu | les factures de chaque pays vérifiées par un validateur extérieur (Mustang) dans les tests |
| Les clients comme choses à part entière, scellés sur le disque d’un ordinateur | oui | non | inconnu | — |
| Les [papiers](papers.md), et leurs renouvellements | oui | oui | inconnu | — |
| Les [stocks](supplies.md), et les tâches faites à partir des courriels d’une boutique | oui | oui | inconnu | — |
| Les lots d’un stock (chaque lot ou boîte arrivé), son code lu dans une image ou par l’appareil photo d’un téléphone | oui | non | inconnu | les tests |
| Les [règles](rules.md) : une seule liste de « quand ceci arrive, faire cela » | oui | non (chaque endroit avait les siennes) | inconnu | — |

## Les sites, les connexions et les agents {#sites}

| Partie | Dans main | Dans la 0.1.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les [sites](sites.md) sur un ordinateur, connectés une fois | oui | oui | l’application web de Proton Mail, utilisée | une page de test qui garde sa connexion |
| Les appels et les clés de sécurité dans les sites | oui | oui | non | le partage d’écran, sur une page de test |
| Les sites sur un téléphone, dans un écran de Sioul ou dans votre navigateur | oui | oui | inconnu | — |
| Les identifiants de Bitwarden, sur un ordinateur | oui | oui | un vrai coffre, utilisé chaque jour (6 octobre 2026) | les valeurs de test de Bitwarden |
| Bitwarden ouvert avec une clé de sécurité sur un téléphone | non | non | — | — |
| Les [signets](bookmarks.md), pages et listes capturées, sur un ordinateur | oui | non | inconnu | les tests |
| [Un agent d’IA](ai-agent.md) (`sioul mcp`) | oui | oui | dans Claude Code (10 novembre 2026) ; pas encore dans Claude Desktop | — |
| Les tickets et les pull requests de [GitHub](for-developers.md) comme tâches, par son extension | oui | forme antérieure (un connecteur intégré à Sioul) | pas avec GitHub lui-même ; l’extension pas encore proposée dans la liste | un GitHub en mémoire, avec le vrai fichier de l’extension |

## Les extensions {#extensions}

Les extensions sont indépendantes et non officielles : ni Planity ni aucune plateforme scolaire ne les font, ne les approuvent ni ne les prennent en charge, et un changement du côté du service peut en arrêter une. [Les extensions](settings.md#extensions)

| Partie | Dans main | Dans la 0.1.0 | Essayé pour de vrai | Doublures seulement |
|---|---|---|---|---|
| Les extensions, offertes par une liste reconnue à sa provenance, le dépôt des extensions sur GitHub (signée à la main jusqu’en décembre 2026) | oui | la liste signée | la liste signée lue et vérifiée, sur un ordinateur et un téléphone ; la liste reconnue à sa provenance : inconnu | la provenance, les redirections, les empreintes et les numéros, face à un web simulé |
| Les rendez-vous et les clients de Planity (Planity 0.2.1) | oui | oui (Planity 0.2.0) | un vrai compte Planity Pro, sous Linux, Windows et Android, chaque jour depuis le 26 novembre 2026, sans problème signalé | des réponses enregistrées |
| Un rendez-vous Planity lié à la fiche de sa cliente ou de son client | oui | non | inconnu | — |
| L’emploi du temps Skolengo (Skolengo 0.1.0) | oui | oui | une vraie plateforme scolaire, sous Android et Windows, décembre 2026, sans problème signalé | des réponses enregistrées |
| L’année scolaire entière de Skolengo et ses vacances, événements annulés gardés (Skolengo 0.2.0) | oui | non | inconnu | des réponses enregistrées, et les vraies réponses du ministère pour deux académies |

## Pas construit {#not-built}

Parmi ce qu’on demande le plus, pas encore dans main : les devis, les relevés bancaires lus dans leurs PDF, la conversion des devises, les états comptables français, les factures électroniques envoyées par une plateforme agréée (nécessaires en France avant septembre 2027), l’envoi différé d’un courriel, l’export de fichiers `.ics`, le changement d’une seule occurrence d’un événement répété, la photo d’un contact changée dans Sioul, les agendas et les contacts de Microsoft, le classement de la page d’un site dans un projet, une tâche découpée en étapes par l’IA, le compagnon d’IA, l’iPhone et l’iPad. Chacun avec ses raisons : [la feuille de route](https://sioul.aurelienpierre.com/dev/roadmap.html) (en anglais).
