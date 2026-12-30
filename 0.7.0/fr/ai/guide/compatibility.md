
# Fonctionne avec {#works-with}

*Cette page répond à : Sioul fonctionne-t-il avec mes serveurs, mes programmes et mes appareils ?* Ce qui reste utilisable si vous arrêtez Sioul : [Votre administratif reste utilisable sans Sioul](without-sioul.md). Quelle application ouvre ce que Sioul garde, système par système : [Toutes les applications qui lisent ce que vous gardez](every-app.md).

Sioul parle des normes ouvertes : il fonctionne donc avec la plupart des serveurs, et à côté des programmes que vous utilisez déjà. Cette page dit, fonction par fonction, ce que chacune demande, et à quel point c’est sûr :

- **Testé** : essayé avec le serveur, le programme ou l’appareil nommé.
- **Attendu** : construit selon la norme qu’ils suivent, pas encore essayé avec eux.
- **Limite** : ce qui ne marche pas, ou moins bien, et pourquoi.
- **Non pris en charge** : pas construit.

Rien ici ne va au-delà de ce qui est construit. Les normes derrière chaque ligne, et où chaque essai est consigné : [la note de conception](https://sioul.aurelienpierre.com/dev/compatibility.html) (en anglais). Lesquelles de ces parties sont dans la version que vous pouvez télécharger, et lesquelles seulement dans la version en développement : [Ce qui est construit, et jusqu’où c’est essayé](status.md).

## En bref {#in-short}

| Domaine | Fonctionne avec | À quel point c’est sûr |
|---|---|---|
| [Courriels](#mail) | tout serveur IMAP et SMTP qui accepte un mot de passe sur une connexion chiffrée ; Gmail et Google Workspace avec un mot de passe d’application, ou en se connectant avec Google avec une clé à vous (pour Workspace, la façon fiable) ; Yahoo Mail avec un mot de passe d’application ; Outlook.com, Hotmail, Live, MSN et Microsoft 365 en se connectant avec Microsoft | **Testé** avec un serveur de test, et une vraie boîte de courriel utilisée chaque jour ; **attendu** ailleurs. Microsoft : **attendu**, essayé contre des doublures seulement. Yahoo : **testé** avec un vrai compte ; Sioul ne peut pas se connecter à un compte auquel Yahoo ne propose aucun mot de passe d’application ([Yahoo Mail](first-steps.md#yahoo-mail)). **Limite** : une adresse Microsoft professionnelle ou scolaire peut demander l’approbation de son organisation |
| [Agendas, tâches et contacts](#calendars-tasks-and-contacts) | tout serveur CalDAV et CardDAV en HTTPS : Nextcloud (celui de Murena aussi), Radicale, Fastmail, Posteo, mailbox.org, iCloud, celui de votre hébergeur | **Testé** avec Radicale, et utilisé chaque jour avec Murena (Nextcloud) depuis le 4 octobre 2026 ; **attendu** avec les autres ; le partage des agendas et de vos disponibilités, les événements d’un enfant et les invitations que vous envoyez essayés contre des imitations seulement. **Limites** : les rappels d’iCloud ; Baïkal doit être réglé sur l’identification Basic |
| [Google](#google) | agendas, contacts et Google Tasks, connexion sur la page de Google | **Attendu** : essayé seulement face à des imitations de Google Tasks et de l’API Calendar de Google |
| [Les autres applications sur les mêmes comptes](#other-apps-on-the-same-accounts) | Thunderbird et les applications de courriel des téléphones ; Nextcloud Tasks, Tasks.org ; DAVx⁵ avec OpenTasks ou jtx Board | **Attendu**, d’après leur code. **Limite** : une attente qu’une autre application a écrite sous la forme propre à la RFC 9253, changée sur Android par DAVx⁵ |
| [Les notes](#notes) | Obsidian, Nextcloud Notes, tout éditeur Markdown | **Testé** sur des fichiers écrits comme chacun les écrit |
| [Partager entre vos appareils](#sharing-between-your-devices) | Nextcloud d’abord ([où en trouver un](#where-to-get-a-nextcloud)) ; toute application qui garde un dossier en accord : Nextcloud, l’eDrive de Murena, Syncthing, Dropbox, Google Drive, OneDrive… | **Testé** avec un simulateur de la façon dont se comportent les applications de synchronisation, et avec eDrive sur un téléphone ; **attendu** avec les autres |
| [Les sites](#sites) | les sites web qui fonctionnent dans Chrome ou Chromium : messageries sécurisées, discussions, appels ; clés de sécurité | **Attendu** ; vu fonctionner avec Proton Mail. **Limites** : sur Android, aucune notification de site rassemblée, ni caméra, ni micro, ni clé de sécurité dans Sioul |
| [Identifiants et clés](#logins-and-keys) | Bitwarden (son cloud, votre propre serveur, Vaultwarden) ; OpenPGP avec GnuPG et les autres logiciels de courriel | GnuPG **testé** dans les deux sens ; Bitwarden **testé** avec un vrai coffre, utilisé chaque jour (6 octobre 2026) |
| [Antivirus et courrier scanné](#antivirus-and-scanned-letters) | ClamAV, Microsoft Defender, Tesseract et Poppler | **Testé** sur Linux ; Defender **attendu** |
| [Agents d’IA](#ai-agents) | Claude Code, Claude Desktop, les autres clients MCP qui lancent un programme | **Testé** seul, et dans Claude Code (10 novembre 2026) ; sa connexion testée dans Claude Desktop sous Windows (8 décembre 2026) |
| [GitHub](#github) | vos tickets et pull requests, lus avec un jeton, par son extension | **Pas testé** avec GitHub lui-même |
| [Systèmes](#systems) | Linux (AppImage, Flatpak), Windows 10 et 11, macOS 13 et suivants ; Android 9 et suivants (un APK) | Linux utilisé chaque jour ; Windows construit et testé par GitHub et lancé par une personne avec les extensions ; macOS construit et testé par GitHub, pas encore lancé par une personne ; Android utilisé chaque jour sur un téléphone, avec moins de parties ([Les limites selon le système](#platform-limits)) |

## Les limites selon le système {#platform-limits}

Sioul fonctionne sous Linux, Windows, macOS et Android, mais pas de la même façon partout, et pas essayé aussi loin partout. Ce qu’il faut savoir avant de choisir un système :

| Où | Ce qui diffère ou manque | À quel point c’est sûr |
|---|---|---|
| **Windows et macOS** | la même fenêtre que sous Linux ; sous Windows, la fenêtre fermée, les rappels ne viennent que tant que Sioul tourne dans la zone de notification | testés par GitHub chaque nuit, construits et testés en entier avant chaque version ; Windows **lancé par une personne** (les extensions Planity et Skolengo, fin novembre et décembre 2026), macOS **pas encore** ; l’antivirus sous Windows construit, jamais lancé là |
| **Android : les appels** | Sioul filtre les appels selon vos règles (sur un téléphone Android seulement ; il ne répond ni n’écoute jamais) | construit, **pas encore essayé sur un téléphone** : seulement des vérifications sur un ordinateur |
| **Android : les sites** | un site s’ouvre dans un écran de Sioul, connecté une fois, ou dans votre navigateur là où le moteur web du téléphone ne peut pas le porter ; Sioul n’y rassemble aucune notification de site, et ne donne à aucun site la caméra, le micro, une clé de sécurité ni une clé d’accès ([Les sites](sites.md#on-a-phone-or-a-tablet)) | construit |
| **Android : les lettres papier** | les scans ne sont pas lus (pas d’OCR) : le téléphone montre les lettres qu’un ordinateur a lues | — |
| **Android : les pièces jointes** | aucun antivirus que Sioul puisse appeler : les pièces jointes ne sont pas vérifiées, et Sioul le dit dans le courriel | — |
| **Android : Bitwarden** | le coffre s’ouvre avec votre mot de passe maître et un code, jamais avec une clé de sécurité | — |
| **Téléphones et tablettes : OpenPGP sur une clé de sécurité** | tenue contre le téléphone (NFC) ou branchée sur son port USB-C | **testé contre une carte de substitution seulement**, pas encore avec une vraie clé ; sur ordinateur, essayé avec une vraie clé sous Linux, pas encore sous Windows ni macOS |
| **Téléphones et tablettes : ce que Sioul garde** | scellé sur le disque du téléphone seulement si vous le choisissez (sur un ordinateur, dès le premier démarrage de Sioul), et pas de ligne de commande, donc pas d’agent d’IA | — |
| **Proton Mail par son Bridge** | pas essayé : le certificat propre au Bridge devrait d’abord être ajouté à votre système ; Proton Mail fonctionne comme [site](#sites) | **pas essayé** |
| **iPhone et iPad** | pas pris en charge | — |

Ce que contient chaque partie de Sioul, la version publiée ou seulement la version en développement, et jusqu’où chacune a été essayée : [Ce qui est construit, et jusqu’où c’est essayé](status.md).

## Courriels {#mail}

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Trouver votre serveur | votre adresse | celui de Murena, à la main ; chaque étape contre des doublures | les fournisseurs qui publient leurs réglages, et ceux de la liste de Thunderbird ; un domaine à vous gardé chez un hébergeur que la liste connaît (les boîtes d’hébergement d’OVH : `ssl0.ovh.net`), ou dont les enregistrements nomment ses serveurs de courriel | un serveur trouvé dans les enregistrements de votre domaine ou en devinant est dit comme tel, à vérifier ; un nom qui n’est qu’un alias du serveur de votre hébergeur n’est pas proposé : tapez le nom que donne votre hébergeur. Pas essayé avec une vraie boîte chez un hébergeur |
| Recevoir et garder les courriels | IMAP sur une connexion chiffrée (port 993, ou 143 avec STARTTLS), votre mot de passe | GreenMail, un serveur de test ; Murena, utilisé chaque jour depuis le 4 octobre 2026 | Fastmail, Posteo, mailbox.org, celui de votre hébergeur, votre propre Dovecot ; iCloud Mail avec un mot de passe d’application | relever ne change rien sur le serveur ; aucune connexion non chiffrée |
| Les codes en quelques secondes | IDLE, que la plupart des serveurs ont | — | la plupart des serveurs | sans lui, Sioul regarde toutes les deux minutes |
| Archiver, supprimer, indésirable, déplacer | MOVE, sinon UIDPLUS ; des dossiers marqués par leur usage | GreenMail : archiver, supprimer | la plupart des serveurs | sans MOVE ni UIDPLUS, l’original reste marqué comme supprimé jusqu’à ce qu’un autre programme le retire ; les dossiers non marqués sont trouvés par leur nom, et une Corbeille, des Indésirables ou des Archives manquants sont créés |
| Ce que les autres programmes ont changé | — | — | tout serveur | lu, signalé, déplacé ou supprimé ailleurs : vu à chaque passage, en demandant les marques de chaque courriel, ce qui est plus lent pour les très gros dossiers |
| Envoyer | SMTP sur le port 465 (chiffré) ou 587 (STARTTLS), votre mot de passe | GreenMail | le serveur d’envoi de votre fournisseur | une copie va dans Envoyés (Gmail et Microsoft rangent la leur) ; aucune connexion non chiffrée |
| Gmail et Google Workspace | un mot de passe d’application, qui demande la validation en deux étapes de Google ; ou « Se connecter avec Google » avec une clé Google à vous, la façon fiable pour Workspace | son serveur atteint à la main ; son refus d’un mot de passe habituel reconnu, dans les tests ; la connexion avec Google contre des doublures seulement | Gmail ; les domaines Workspace, reconnus par leurs serveurs de courriel | « Tous les messages » sert d’archive. Pas essayé contre Google lui-même. L’accès à Gmail est restreint par Google : pas avec la clé de Sioul. L’aide de Google dit que les mots de passe d’application peuvent ne pas être disponibles pour le compte d’un travail, d’un établissement scolaire ou d’une autre organisation, avec des clés de sécurité pour seule seconde étape, ou avec la Protection Avancée ; Workspace ne prend plus de nom d’utilisateur et de mot de passe d’autres applications depuis le 1er mai 2025, appareils de bureau à part ; un changement de mot de passe révoque tous les mots de passe d’application |
| Yahoo Mail | un mot de passe d’application, créé sur la page de sécurité de votre compte Yahoo (login.yahoo.com/account/security, sous « Connexions externes »), que Yahoo ne propose que dans un navigateur déjà utilisé plusieurs jours de suite pour vous connecter à Yahoo | ses serveurs lus dans la liste de Thunderbird, et son refus d’un mot de passe reconnu à la réception et à l’envoi, dans les tests, contre des doublures seulement | yahoo.com et ses domaines par pays (yahoo.fr…), ymail.com, myyahoo.com, rocketmail.com | jamais le mot de passe de votre compte Yahoo ; pas de connexion sur la page de Yahoo elle-même. Essayé avec une boîte Yahoo sous Windows en décembre 2026, jusqu’à ce que Yahoo refuse son mot de passe d’application sans en proposer de nouveau ([Yahoo Mail](first-steps.md#yahoo-mail)) |
| Outlook.com, Hotmail, Live, MSN ; Microsoft 365 | « Se connecter avec Microsoft », sur la page de Microsoft ; pour Outlook.com, IMAP activé dans ses paramètres ; en professionnel ou scolaire, l’approbation de votre organisation là où elle garde les réglages par défaut de Microsoft, et IMAP et le SMTP authentifié permis pour votre boîte | sa connexion, ses réponses IMAP et SMTP, contre des doublures seulement | Outlook.com et ses domaines par pays ; les domaines Microsoft 365, reconnus par leurs serveurs de courriel | aucun mot de passe, mots de passe d’application compris ; « Non vérifié » sur la page de Microsoft tant que l’éditeur de Sioul n’est pas vérifié ; les agendas et contacts de Microsoft ne sont pas atteints. Pas essayé contre Microsoft lui-même |
| Les courriels chiffrés | OpenPGP, en PGP/MIME | GnuPG 2.4, dans les deux sens | Thunderbird, Proton, tout programme qui lit le PGP/MIME | voir [Identifiants et clés](#logins-and-keys) |

**Non pris en charge** :

- **Microsoft avec un mot de passe ou un mot de passe d’application** : Microsoft ne prend plus ni l’un ni l’autre des logiciels de courriel (Outlook.com, Hotmail et Live depuis le 16 septembre 2024 ; l’IMAP de Microsoft 365 depuis 2022) : Sioul se connecte sur la page de Microsoft à la place. **Les agendas et contacts de Microsoft** : Microsoft ne propose ni CalDAV ni CardDAV. Les nuages nationaux de Microsoft (21Vianet en Chine, le gouvernement des États-Unis).
- **Gmail avec la clé Google de Sioul** : Google restreint l’accès complet aux courriels, et la clé de Sioul n’est pas vérifiée pour cela. Utilisez un mot de passe d’application, ou une clé Google à vous ([Google](#google)).
- Les serveurs JMAP, POP3, et les protocoles propres à Exchange.
- **Proton Mail par son Bridge** : pas essayé. Sioul ne fait confiance qu’aux certificats auxquels votre système fait confiance : celui du Bridge devrait d’abord être ajouté à votre système. Proton Mail fonctionne comme [site](#sites).

### La même boîte de courriel dans d’autres programmes {#the-same-mailbox-in-other-programs}

Thunderbird, l’application de courriel de votre téléphone et le webmail voient la même boîte de courriel :

- Relever les courriels ne marque rien comme lu. Ouvrir un courriel dans Sioul le marque comme lu sur le serveur, comme dans tout logiciel de courriel.
- Archiver, supprimer, indésirable et déplacer arrivent sur le serveur dix secondes après votre geste, comme de vrais déplacements : les autres programmes les voient. **Indésirable** et **Pas indésirable** marquent aussi le courriel pour le filtre anti-spam du serveur.
- Ce que font les autres programmes (lu, signalé, déplacé, supprimé) revient dans Sioul à chaque passage.
- Vos filtres et votre propre filtre à indésirables trient la boîte de réception sur le serveur : les autres programmes la trouvent triée. L’ordinateur dont vous vous servez trie tout de suite. Le reste du temps, tant qu’un téléphone reste à jour en arrière-plan, c’est lui qui trie, tous les quarts d’heure, et toutes les heures la nuit ; sinon, l’ordinateur dont vous vous êtes servi en dernier, tant que Sioul ou `sioul watch` y tourne ([Comment Sioul est construit](how-it-is-built.md#mail-sorted-for-every-client)).
- Sioul ne crée un dossier Corbeille, Indésirables, Archives, Envoyés ou Brouillons que si le serveur n’en a pas (jamais sur Gmail, dont les libellés existent toujours), et ne supprime un dossier que vous avez créé qu’après vous l’avoir demandé, ses courriels d’abord mis dans la corbeille propre au serveur.
- Répondre depuis Sioul ne marque pas le courriel comme répondu sur le serveur.
- Les brouillons sont gardés dans Sioul et voyagent entre vos appareils par le partage ; une copie de chacun va dans le dossier Brouillons de votre serveur, si bien que les autres programmes la voient (celle d’un brouillon chiffré est chiffrée pour votre propre clé). Un brouillon qu’un autre programme y écrit reste celui de ce programme : Sioul ne le prend pas pour un des siens ([Écrire](mail.md#writing)).

## Agendas, tâches et contacts {#calendars-tasks-and-contacts}

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Trouver votre compte | votre adresse ; sinon l’adresse du serveur, donnée une fois | ceux de Murena, à la main ; Radicale | les serveurs qui publient les adresses de la norme ; Fastmail, iCloud, Posteo, mailbox.org et les hébergeurs cPanel sont connus | une redirection vers un autre domaine n’est pas suivie : donnez l’adresse du serveur |
| Les événements et les contacts, dans les deux sens | CalDAV et CardDAV en HTTPS, votre mot de passe | Radicale, un serveur de test ; Murena (Nextcloud), utilisé chaque jour depuis le 4 octobre 2026 | Nextcloud ailleurs, Fastmail, Posteo, mailbox.org, SOGo, celui de votre hébergeur ; iCloud avec un mot de passe d’application | aucun serveur non chiffré. **Baïkal** : réglez son « WebDAV authentication type » sur Basic ; celui par défaut, Digest, n’est pas pris en charge |
| Seulement ce qui a changé | les jetons de synchronisation, sinon l’étiquette de chaque élément | Radicale ; une imitation dans les tests | la plupart des serveurs | sans jetons de synchronisation, l’étiquette de chaque élément est comparée à chaque passage, ce qui est plus lent |
| Les tâches | des listes de tâches | Murena (Nextcloud), utilisé chaque jour depuis le 4 octobre 2026 | les serveurs dont les agendas acceptent les tâches, celui de Nextcloud parmi eux | **iCloud** : les rappels mis à niveau depuis iOS 13 ne sont accessibles à aucun programme CalDAV. **Google** : par Google Tasks ([plus bas](#google)) |
| Étapes, attentes, liens, types, coûts | un serveur qui garde ce qu’on lui donne, lignes inconnues comprises | Murena (Nextcloud), utilisé chaque jour depuis le 4 octobre 2026 | les serveurs qui gardent les tâches telles qu’on les envoie, celui de Nextcloud parmi eux | les autres applications peuvent en perdre une partie en enregistrant une tâche ([plus bas](#other-apps-on-the-same-accounts)) |
| Une tâche fixée à une heure | un événement dans un agenda qui accepte les événements, lié à la tâche dans les deux sens | ses morceaux, dans les tests | les serveurs dont les agendas acceptent les événements, celui de Nextcloud parmi eux | l’heure n’est pas le début de la tâche, que les serveurs qui vérifient (celui de Nextcloud) refusent avec une heure quand la date demandée n’en a pas : c’est un créneau, un événement dans l’agenda que vous choisissez, sinon dans celui où vont les nouveaux événements, que toute application d’agenda montre ([Tâches](tasks.md#pinned-to-a-time)). Déplacé ou supprimé dans une autre application, la tâche suit à la synchronisation suivante. Pas encore essayé chez Google, qui ajoute vos rappels par défaut à chaque créneau |
| Nouvelles listes, nouveaux agendas et carnets d’adresses ; les renommer ; la couleur d’un agenda et sa suppression | les requêtes de la norme pour les créer, les renommer et les supprimer | des imitations seulement | Nextcloud et la plupart des serveurs | chez Google, les agendas par son API Calendar et les listes de tâches par Google Tasks ([plus bas](#google)) ; aucun nouveau carnet d’adresses là-bas. Un agenda supprimé est d’abord gardé en copie `.ics` datée sur votre appareil |
| Les catégories des contacts | les catégories de la fiche elle-même | des fiches écrites comme Nextcloud les écrit | Nextcloud Contacts (ses groupes) ; DAVx⁵ réglé pour garder les groupes en catégories | les groupes gardés comme fiches à part (la façon d’Apple, et l’autre réglage de DAVx⁵) ne sont pas lus comme catégories : un tel groupe apparaît comme une fiche |
| Des contacts depuis un fichier | un fichier vCard (`.vcf`, versions 2.1, 3.0 et 4.0) ou un fichier CSV (`.csv`) | des fichiers écrits pour les tests | les fichiers tels qu’un téléphone, Google, Outlook ou un Nextcloud les écrivent | un contact déjà là, par la même adresse ou le même numéro, est complété, jamais doublé ; sur Android, le fichier s’ouvre avec Sioul depuis là où il est ([Contacts](contacts.md#importing)) |
| Les invitations | reçues par courriel ; votre réponse repart par courriel | Radicale, une invitation acceptée | le logiciel de courriel de l’organisateur, quel qu’il soit | votre réponse est gardée sur votre propre ligne dans la copie que tient votre agenda ; si un serveur qui planifie lui-même les réunions écrit alors aussi à l’organisateur n’est pas vérifié |
| Inviter des personnes | une réunion que vous organisez, ses invités dedans (RFC 5545), chacun prévenu comme le dit son fichier (RFC 6638 §7.1, `SCHEDULE-AGENT`) : faite dans Sioul, une invitation (iTIP, RFC 5546) dans vos brouillons ; faite ailleurs, envoyée par votre serveur quand il planifie lui-même les réunions (RFC 6638, `calendar-auto-schedule`), un nouveau lieu ou titre lui étant demandé (`SCHEDULE-FORCE-SEND`, §7.3), sinon dans vos brouillons | des simulations seulement : un serveur qui dit planifier, un serveur simple, un serveur qui répond par une erreur | Nextcloud les envoie lui-même pour une réunion faite ailleurs, pour l’adresse de votre compte là-bas, dans un agenda à vous (sabre/dav, lu : il respecte `SCHEDULE-AGENT=CLIENT` et `SCHEDULE-FORCE-SEND`) ; Radicale, Baïkal par défaut et les agendas de cet appareil : depuis vos brouillons | un agenda partagé avec vous : une réunion faite ailleurs n’y est pas changée, puisque son serveur y prévient vos invités ou non selon sa version (Nextcloud le fait depuis la version 30, ses sources le montrent ; la 29 non) ; une réunion faite dans Sioul y part de vos brouillons ; un agenda dont son serveur ne dit pas à qui il est : de même. Chaque adresse par laquelle votre serveur vous connaît compte comme la vôtre. **Google** : son CalDAV dit prendre en charge la planification en partie, et sa documentation ne dit pas s’il écrit à vos invités ; une réunion faite ailleurs dans un agenda Google n’est pas changée depuis Sioul tant que le serveur de Google ne répond pas clairement à la vérification de Sioul qu’il planifie, et une réunion faite dans Sioul y part de vos brouillons, que Google enverrait aussi s’il ne respectait pas `SCHEDULE-AGENT=CLIENT` : pas essayé chez Google ([Agenda](agenda.md#inviting-people)) |
| Partager un agenda | le partage propre au serveur : sur Nextcloud, son partage et sa publication (`oc:invite`, `oc:share`, `cs:publish-calendar`) ; chez Google, les règles d’accès de l’agenda, par son API Calendar | des imitations seulement | Nextcloud, avec les personnes et les groupes du même serveur, toute autre personne par le lien en lecture seule ; Google | un autre serveur ne partage que s’il dit partager comme Nextcloud ; sinon sa ligne dit « Ce serveur ne partage pas depuis Sioul. » ([Agenda](agenda.md#agendas-on-their-servers)) |
| Partager vos disponibilités | la façon propre à votre serveur quand il y en a une : chez Google, un agenda partagé pour ses heures prises seulement (`freeBusyReader`) ou ses heures prises publiques ; le lien d’heures prises de Fastmail ; une page de rendez-vous (les Rendez-vous de Nextcloud, les plannings de rendez-vous de Google) ; ailleurs, un agenda d’heures prises que tiennent vos appareils, partagé sur un Nextcloud avec un utilisateur, un groupe, un utilisateur d’un autre Nextcloud ou par son lien | des imitations seulement | Nextcloud (les utilisateurs d’un autre Nextcloud depuis la version 32), Google, Fastmail ; les outils de réservation qui lisent le lien d’un agenda (cal.com) | Google montre les heures exactes de vos événements, sans le temps que vous gardez autour ; un agenda d’heures prises est aussi frais que le dernier de vos appareils qui l’a mis à jour ([Agenda](agenda.md#your-availability)) |
| L’événement d’un enfant dont vous vous chargez | une copie dans votre propre agenda, liée à l’événement de l’enfant (`RELATED-TO`, `URL`, `X-SIOUL-LINK` de Sioul), son UID tiré de celui de l’enfant ; qui s’en charge écrit comme une ligne propre à Sioul (`X-SIOUL-TAKEN-BY`), jamais comme un invité ; là où Sioul ne peut pas écrire l’agenda de l’autre parent, une invitation (iTIP) rédigée pour lui ou elle, marquée `SCHEDULE-AGENT=CLIENT` | des imitations seulement | les serveurs qui gardent les lignes qu’on leur donne, celui de Nextcloud parmi eux ; le propre logiciel de courriel de l’autre parent, pour l’invitation | pas essayé chez Google, Outlook ni Nextcloud ; on n’a pas vérifié si Google garde les lignes de Sioul sur les événements, et là où un serveur les perd, l’UID seul relie la copie ([Agenda](agenda.md#childrens-events)) |
| Un fichier d’agenda (`.ics`) | un fichier d’événements (iCalendar), et Sioul choisi pour ouvrir ces fichiers | des fichiers écrits pour les tests : un fuseau horaire, un organisateur, des alarmes | les réservations, les billets et les fichiers que les sites proposent de télécharger | un mégaoctet au plus ; les tâches qu’il contient sont laissées de côté, et une réponse ou une annulation ne se lit que depuis un courriel ; aucune réponse ne part vers son organisateur ([Agenda](agenda.md#a-calendar-file)) |
| Un agenda par son adresse web | un agenda publié en fichier `.ics` à une adresse `https://` (`webcal://` est lu comme `https://`) | des imitations seulement : des redirections, une page à la place d’un agenda, une réponse trop grosse, des réponses comme Moodle les donne | les emplois du temps de Moodle et de PRONOTE là où l’établissement permet de les exporter, tout agenda publié en fichier ; les jours fériés de France (les fichiers d’Etalab) et les vacances scolaires (ceux du ministère de l’Éducation nationale), prêts à l’emploi | en lecture seule, et chaque appareil le lit lui-même ; dix mégaoctets et vingt mille événements au plus ; une adresse de votre propre réseau est refusée. Pas essayé avec une vraie adresse ([Agenda](agenda.md#calendars-by-their-address)) |
| Vos proches | rien sur un serveur | — | — | jamais écrits dans une fiche de contact (aucune ligne vCard `RELATED`), si bien que les autres applications ne les voient pas ; ils voyagent entre vos appareils scellés, par le partage propre à Sioul ([Contacts](contacts.md#household)) |
| Changé à deux endroits à la fois | l’étiquette de chaque élément | une imitation dans les tests | tout serveur | la version du serveur l’emporte ; la vôtre est gardée parmi les versions précédentes, à remettre depuis la fenêtre, et la ligne d’état le dit |

## Google {#google}

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Se connecter | la page de Google, dans votre navigateur | ses morceaux, dans les tests | Google | pas encore essayé avec Google lui-même. Avec une clé Google à vous laissée « en test », Google met fin à chaque connexion au bout de sept jours ([la note de conception](https://sioul.aurelienpierre.com/dev/google.html#your-own-google-key), en anglais) |
| Les agendas | le CalDAV de Google ; pour les créer, les renommer, les recolorer, les supprimer et les partager, l’API Calendar de Google (une clé Google à vous doit l’avoir activée) | une imitation de l’API Calendar | Google | pas de tâches dans un agenda Google ; l’agenda principal d’un compte Google n’est jamais supprimé ; Google ajoute vos rappels par défaut à chaque événement, et décale les événements écrits sans fuseau horaire |
| Les contacts | le CardDAV de Google | — | Google | Google garde l’ancienne version des vCard : les libellés, les anniversaires sans année et les champs plus récents sont perdus, ce qui est dit avant qu’un contact n’y aille ; aucun nouveau carnet d’adresses |
| Les tâches | Google Tasks | une imitation de Google Tasks | Google Tasks | Google garde un titre, des notes, fait ou non, un jour, et un niveau d’étapes ; le reste est grisé dans le formulaire de la tâche, en disant pourquoi |
| Gmail | un mot de passe d’application, ou « Se connecter avec Google » avec votre propre clé | voir [Courriels](#mail) | | |

## Les autres applications sur les mêmes comptes {#other-apps-on-the-same-accounts}

Vos tâches, vos événements et vos contacts sont standard : toute application sur le même serveur les montre. Ce qu’une application garde des lignes propres à Sioul quand elle enregistre une tâche dépend d’elle. Ceci a été lu dans leur code source les 6 et 8 octobre 2026, pas encore essayé avec Sioul :

| Application | Étapes | Attentes | Liens, types, coûts, ressentis | À quel point c’est sûr |
|---|---|---|---|---|
| Nextcloud Tasks, sur le web | montrées comme sous-tâches | gardées | gardés | **attendu** |
| Tasks.org, avec sa propre synchronisation CalDAV | montrées comme sous-tâches | gardées | gardés | **attendu** |
| Tasks.org ou OpenTasks, par DAVx⁵ | montrées comme sous-tâches | gardées telles que Sioul les écrit depuis le 27 octobre 2026 ; une attente sous la forme propre à la RFC 9253 (celle d’une autre application) montrée comme une étape, et réécrite comme telle quand le téléphone change la tâche | gardés | **attendu** ; pour le gestionnaire de comptes de Murena, **essayé** en rejouant son code (plus bas) |
| jtx Board, par DAVx⁵ | montrées comme sous-tâches | gardées telles que Sioul les écrit depuis le 27 octobre 2026 ; une attente sous la forme propre à la RFC 9253 perdue quand le téléphone change la tâche | gardés | **attendu** |
| L’agenda d’Android, par DAVx⁵ (événements) | — | — | gardés | **attendu** |
| TaskNotes pour Obsidian, par tasknotes-caldav | pas vérifié | **lues à l’envers** : il écrit une attente dans la tâche qui attend, à l’inverse de la RFC 9253, si bien que Sioul montre l’autre tâche comme celle qui attend ([Tâches](tasks.md#waits-in-other-caldav-programs)) | pas vérifié | **limite** |
| Thunderbird, Calendrier et Rappels d’Apple, Evolution, KOrganizer | pas vérifié | pas vérifié | pas vérifié | une application qui réécrit une tâche à partir de ce qu’elle comprend seulement perd le reste |
| Google Tasks | un niveau | pas gardées | pas gardés | **limite** : grisé dans Sioul, en disant pourquoi |

!!! warning "Les attentes sur Android, par DAVx⁵"
    Avec OpenTasks, Tasks.org ou jtx Board par DAVx⁵, changer sur Android une tâche liée à une autre par une attente sous la forme propre à la RFC 9253 (comme une autre application l’écrit), même la cocher comme faite, change l’attente en étape, ou la perd. Les attentes propres à Sioul, comme il les écrit depuis le 27 octobre 2026 (et a réécrit une fois celles qu’il avait écrites avant), restent telles quelles.

!!! note "Le gestionnaire de comptes de Murena, sur /e/OS"
    Sa version d’octobre 2026 (sur ical4j 3.2.13) plantait en envoyant une tâche qui portait un lien, un type ou un projet tels que la RFC 9253 les écrit, puis ne synchronisait plus cette liste dans aucun sens. Depuis le 27 octobre 2026, Sioul les écrit sous ses propres noms, et a réécrit une fois, sous sa forme, les tâches et les événements déjà sur votre serveur ; ils se lisent ici de la même façon. Vérifié en rejouant le code même du gestionnaire de comptes sur des doublures d’une vraie liste (chaque tâche passe, deux fois), pas encore sur un appareil lui-même. Si un changement fait sur Android avant y restait bloqué, décochez la liste dans le gestionnaire de comptes et cochez-la de nouveau : la liste redescend entière, ce changement perdu ; notez donc de quelle tâche il s’agissait, pour la marquer de nouveau.

## Les notes {#notes}

Entièrement compatibles avec un coffre Obsidian et avec Nextcloud Notes, côte à côte : [Les notes](notes.md#the-same-folder-as-obsidian-and-nextcloud-notes).

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Un coffre Obsidian | le coffre choisi comme dossier de notes de Sioul | des fichiers écrits comme Obsidian les écrit (liens wiki, images incluses, étiquettes, en-tête, alias, sa corbeille) | Obsidian, sur l’ordinateur et sur le téléphone, par votre synchronisation | Sioul ne lit jamais les réglages propres d’Obsidian (`.obsidian`) |
| Nextcloud Notes | le dossier Notes de votre Nextcloud, synchronisé sur l’appareil | des fichiers écrits comme Nextcloud Notes les écrit (`.txt` ou `.md`, catégories en dossiers) | Nextcloud Notes sur le web et dans ses applications pour téléphone | Sioul lit le dossier synchronisé, pas l’application Notes de Nextcloud : le dossier doit être sur l’appareil |
| Tout autre éditeur | des fichiers Markdown simples | — | tous | une note changée ailleurs pendant qu’elle est ouverte dans Sioul est gardée à côté, « (conflit …) », jamais écrasée |

## Partager entre vos appareils {#sharing-between-your-devices}

Le partage n’a besoin que d’un dossier qu’une application de synchronisation garde en accord entre vos appareils : les nouveaux fichiers, et les fichiers qui grandissent, doivent arriver un jour chez les autres. Rien n’a besoin d’être renommé, effacé ni verrouillé. Comment cela marche : [Partager entre vos appareils](sharing.md).

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Le dossier de partage, sur un ordinateur | un dossier que votre application de synchronisation garde en accord | un simulateur de la façon dont les applications de synchronisation transportent les fichiers : chaque changement dans les deux sens (comme le client de Nextcloud, Dropbox, Google Drive et OneDrive), en retard et dans le désordre, des copies plus anciennes remises, des fichiers gardés en ligne seulement | le client de Nextcloud (celui de Murena aussi), ownCloud, Syncthing, Dropbox, Google Drive, OneDrive, iCloud Drive, pCloud, Seafile | fichiers gardés en ligne seulement : réglez le dossier de partage pour qu’il reste « toujours sur cet appareil » |
| Le dossier de partage, sur Android | l’accès d’Android à tous les fichiers ; un dossier que l’application de synchronisation garde sur l’appareil | l’eDrive de Murena 1.9.2, sur /e/OS : le dossier est arrivé à son examen complet suivant | l’application de Nextcloud, Syncthing, FolderSync, Autosync | eDrive ne transporte que Documents, Pictures, Music… : partagez par `Documents/Sioul`. Il n’efface jamais ce qui a été effacé ailleurs : comptez la place deux fois. Seul eDrive est prié de regarder tout de suite ; les autres applications apportent les changements à leur rythme, souvent toutes les demi-heures |
| Les notes et les papiers, transportés par Sioul | un dossier de notes qu’aucune application de synchronisation ne transporte (pour les papiers, une fois les listes de Sioul déplacées : un dossier des papiers et un dossier des courriers qu’aucune application de synchronisation ne transporte) | le simulateur | — | refusé là où une application de synchronisation transporte déjà ce dossier. Reconnus : Nextcloud, Dropbox, Syncthing, et les dossiers nommés ownCloud, Sync, OneDrive, pCloudDrive ou Seafile. **Pas reconnus** : Google Drive, Insync, rclone, MEGA : laissez Notes désactivé là où ils transportent vos notes |
| Changé sur deux appareils | — | le simulateur | — | les deux versions sont gardées, l’une nommée « (conflit …) » ; les copies en conflit des applications de synchronisation ne sont jamais lues |

### Où trouver un Nextcloud {#where-to-get-a-nextcloud}

Nextcloud est le moyen de synchronisation avec lequel Sioul est testé, et le seul que Sioul atteint lui-même, en WebDAV : en secours quand une application de synchronisation sur Android est en retard, ou sans aucune application de synchronisation, Sioul tenant le dossier à jour lui-même ([pourquoi](sharing.md#when-the-sync-app-is-late)). Tout compte Nextcloud convient ; le même compte peut aussi tenir vos agendas, vos tâches et vos contacts. Les fichiers de Sioul sont petits : quelques mégaoctets, davantage si vous partagez vos notes et vos papiers.

| Où | Gratuit | Payant | Remarques |
|---|---|---|---|
| [Murena](https://murena.io/signup), France | 1 Go | de 20 Go à 2 To | le compte avec lequel Sioul est testé ; courriels, agendas, contacts et fichiers en un seul |
| [Zaclys](https://www.zaclys.com/), France | une offre gratuite | 12 € par an | un petit hébergeur français de logiciels libres |
| [CHATONS](https://entraide.chatons.org/), France | selon l’hébergeur | selon l’hébergeur | un collectif d’hébergeurs éthiques : cherchez « cloud » ou « Nextcloud » |
| [Hetzner Storage Share](https://www.hetzner.com/storage/storage-share/), Allemagne | — | à partir de 1 To | un Nextcloud tenu à jour par Hetzner, dans son centre de données de Falkenstein |
| [La liste de Nextcloud](https://nextcloud.com/sign-up/) | de 2 à 5 Go | plus d’espace, un serveur à vous | des hébergeurs dans plusieurs pays ; les offres payantes financent les comptes gratuits |
| [Votre propre serveur](https://nextcloud.com/install/) | — | — | Nextcloud est un logiciel libre ; un petit serveur ou un Raspberry Pi suffit pour une personne |

Vérifié le 6 octobre 2026. Les offres changent : lisez les conditions de chaque hébergeur, et où vos fichiers sont gardés, avant de choisir.

**Pour les données de vos patients**, un professionnel de santé a besoin d’un hébergeur certifié pour les garder, dont le certificat couvre son Nextcloud : [Données de santé et hébergeur certifié](health-data.md#choosing-a-nextcloud-host).

## Les sites {#sites}

Les sites tournent dans Qt WebEngine, le moteur de Chromium, dans un profil à eux, à part de votre navigateur habituel.

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Les sites web | — | l’application web de Proton Mail, utilisée | les sites qui fonctionnent dans Chrome ou Chromium | se connecter avec Google dans un site peut être refusé : Google bloque les connexions dans les navigateurs intégrés |
| Rester connecté | les cookies et le stockage du site, gardés ; chaque page fermée comme un navigateur ferme ses onglets quand Sioul se ferme | une page de test qui garde sa connexion comme Discord | la plupart des sites | Sioul tué (un plantage, une coupure de courant) perd ce que ses pages gardaient |
| Les notifications | celles du site | — | tout site qui envoie des notifications | gardées pour vos heures ([Les sites](sites.md#notifications-at-your-pace)) |
| Les appels | le micro, la caméra et le haut-parleur, permis site par site ; partager un écran, une fenêtre ou rien, choisi dans la fenêtre de Sioul | partager l’écran : une page de test, sur un écran que personne ne voit | les appels des discussions et des sites de visioconférence qui fonctionnent dans Chrome | le plein écran n’est pas disponible |
| Les clés de sécurité (FIDO2, WebAuthn) | une clé USB comme une YubiKey ; sur Linux, un Qt WebEngine construit avec udev (celui de Fedora l’est) | une YubiKey 5, sous Linux, dans un site et pour un coffre Bitwarden | GitHub, Google, Proton, Bitwarden | les clés d’accès gardées dans un téléphone ou dans le système : pas sur Linux ni macOS. Sur Windows, la boîte de dialogue de Windows elle-même demande. Un simple toucher ne montre rien dans Sioul |
| Les téléchargements et les PDF | — | — | — | les téléchargements vont dans votre dossier de téléchargements ; un PDF s’ouvre dans la vue du site |
| Les identifiants de Bitwarden | voir [Identifiants et clés](#logins-and-keys) | | | |
| Sur Android | le moteur web d’Android (Android System WebView), version 120 ou suivante | — | — | un site s’ouvre dans un écran de Sioul, connecté une fois, ou dans votre navigateur là où le moteur ne peut pas le porter ; aucune notification rassemblée, ni caméra, ni micro, ni position, ni clé de sécurité, ni clé d’accès ([Les sites](sites.md#on-a-phone-or-a-tablet)) |

## Identifiants et clés {#logins-and-keys}

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Les identifiants de Bitwarden | votre compte Bitwarden : bitwarden.com, bitwarden.eu, votre propre serveur ou Vaultwarden, en HTTPS | un vrai coffre dans le cloud de Bitwarden, utilisé chaque jour (6 octobre 2026) ; son déchiffrement vérifié sur les propres valeurs de test de Bitwarden | votre propre serveur ou Vaultwarden | lecture seule : rien n’est écrit dans votre coffre. Duo comme deuxième étape : non pris en charge. Sur Android : pas de clé de sécurité |
| Les mots de passe de vos comptes | le trousseau de votre système | Linux, utilisé chaque jour | le Gestionnaire d’identification de Windows, le Trousseau d’accès de macOS, le KeyStore d’Android | les mots de passe ne voyagent jamais entre vos appareils |
| Les courriels chiffrés (OpenPGP) | votre clé, faite dans Sioul ou importée de GnuPG | GnuPG 2.4, dans les deux sens : signé, chiffré, falsifié ; une YubiKey 5 portant la clé (8 octobre 2026) : renouvelée, signé, chiffré, ouvert | Thunderbird, Proton, tout programme qui lit le PGP/MIME ; l’annuaire de clés web de leur domaine (WKD), keys.openpgp.org | Sioul garde ses propres clés et ne lit ni n’écrit jamais celles de GnuPG. Les clés sur une clé de sécurité (une carte OpenPGP : YubiKey, Nitrokey) : sur ordinateur, par le service des cartes à puce du système (pcscd sous Linux) ; essayé avec une vraie clé sous Linux, pas encore sous Windows ni macOS ; sur téléphone, tenue contre lui (NFC) ou branchée sur son port USB-C, testé avec une carte de remplacement, pas encore avec une vraie clé. Vos clés secrètes restent sur leur appareil |

## Antivirus et courrier scanné {#antivirus-and-scanned-letters}

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Les pièces jointes vérifiées, sur Linux et macOS | ClamAV, des paquets de votre système ou de Homebrew | Linux sans ClamAV : Sioul demande d’abord, et donne la commande qui l’installe | ClamAV, son démon ou son scanner | le Flatpak n’atteint pas le ClamAV de votre système : là, Sioul demande d’abord. Aucun antivirus sur Android |
| Les pièces jointes vérifiées, sur Windows | Microsoft Defender, ou un autre antivirus qui répond à l’interface d’analyse de Windows (AMSI) ou à son service des pièces jointes | Windows sans antivirus activé, ou un qui ne répond pas : Sioul demande d’abord, en disant que le fichier n’a pas été vérifié | l’antivirus de Windows | construit, jamais lancé sur Windows pour l’instant |
| Le courrier scanné, lu | Tesseract et Poppler | Tesseract, à la main, sur une lettre française dessinée en image | Linux, Windows et macOS avec les deux installés | le Flatpak ne contient ni l’un ni l’autre : s’il lit les scans n’est pas vérifié. Pas sur Android |

## Agents d’IA {#ai-agents}

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Un agent sur cet ordinateur | un client MCP qui lance `sioul mcp` ([où est `sioul` dans chaque paquet](install.md#the-command-line)) ; un téléphone ou une tablette n’a pas de ligne de commande | le serveur seul, dans ses tests et à la main | Claude Code, Claude Desktop, les autres clients MCP qui lancent un programme ; des modèles locaux par un tel client | essayé dans Claude Code le 10 novembre 2026 (ses outils listés, l’un lu) ; sa connexion testée dans Claude Desktop sous Windows le 8 décembre 2026 |
| Un agent sur Internet | — | — | — | **non pris en charge** : ChatGPT n’atteint les serveurs que par Internet |
| La lecture par l’IA d’une adresse protégée | votre clé Anthropic | une imitation du service d’Anthropic | Anthropic | seulement pour une adresse que vous protégez, quand vous le permettez ([Le Porche](porch.md#a-public-address-protected)) |

Comment en connecter un, et ce qu’il peut voir : [Avec un agent d’IA](ai-agent.md).

## GitHub {#github}

| Fonction | Ce qu’il faut | Testé avec | Attendu avec | Limites |
|---|---|---|---|---|
| Vos tickets et vos pull requests comme tâches, par l’extension GitHub | un jeton à droits fins, en lecture seule | la porte des tâches avec des tickets inventés | github.com | pas essayé avec GitHub lui-même. Rien n’est écrit sur GitHub. GitHub Enterprise Server, GitLab, Codeberg : non pris en charge |

## Systèmes {#systems}

| | Linux | Windows | macOS | Android |
|---|---|---|---|---|
| Paquet | AppImage, Flatpak, ou depuis les sources | un installateur, Windows 10 et 11 (64 bits) | une image disque, macOS 13 et suivants | un APK de la page des versions, installé à la main (Android 9 et suivants, 64 bits) |
| À quel point c’est sûr | utilisé chaque jour, sur Fedora | testé par GitHub chaque nuit et avant chaque version, lancé par une personne avec les extensions | de même | utilisé chaque jour sur un téléphone (Android 16) |
| Les mots de passe sont gardés dans | votre trousseau (GNOME Keyring, KWallet) | le Gestionnaire d’identification | le Trousseau d’accès | le KeyStore d’Android |
| Les rappels, fenêtre fermée | oui | tant que Sioul tourne dans la zone de notification ; aucun une fois quitté | oui | les médicaments, le réveil et les rappels des événements ; les nouveaux courriels et les codes tant que le téléphone partage et reste à jour en arrière-plan |
| Courriels triés sur le serveur | tout de suite pendant que vous vous servez de Sioul sur cet ordinateur ; sinon tant que Sioul ou `sioul watch` tourne, sauf si un téléphone s’en charge | de même | de même | tous les quarts d’heure, et toutes les heures la nuit, tant que le téléphone partage et reste à jour en arrière-plan ; vos ordinateurs le lui laissent quand vous n’êtes pas devant eux |
| Les notifications | oui, avec des boutons ; le temps qui court | oui | oui | les médicaments, le temps qui court, le réveil, les rappels des événements, les nouveaux courriels, un code que vous avez demandé, un repas, une sieste ou la nuit qui arrivent, la fin de la journée |
| Les pièces jointes vérifiées | ClamAV, s’il est installé (pas dans le Flatpak) | Microsoft Defender | ClamAV, de Homebrew | non |
| Le courrier scanné, lu | Tesseract et Poppler, s’ils sont installés | de même | de même, de Homebrew | non |
| Les sites | dans Sioul | dans Sioul | dans Sioul | dans Sioul, sans leurs notifications, ou dans votre navigateur |
| Les clés de sécurité dans les sites | clés USB, leur code PIN demandé par Sioul | la boîte de dialogue de Windows | clés USB pas vérifiées ; pas de Touch ID | celles de votre navigateur |
| L’**Itinéraire** d’un événement | un lien `geo:` quand une application ou un gestionnaire est réglé pour eux, comme le nomme `xdg-mime query default x-scheme-handler/geo`, sinon la page d’OpenStreetMap | un lien `geo:` quand une application a enregistré le protocole `geo`, sinon la page d’OpenStreetMap ; pas encore vérifié | un lien `geo:` quand une application est enregistrée pour lui, comme le dit LaunchServices, sinon les cartes d’Apple dans le navigateur ; pas encore vérifié | un lien `geo:`, que la plupart des applications de cartes prennent ; la page d’OpenStreetMap quand aucune ne le fait |

Sur Ubuntu 24.04 et suivants, l’AppImage fait tourner les sites sans le bac à sable de Chromium : préférez-y le Flatpak ([Installer](install.md#download)). **Non pris en charge** : iPhone et iPad.

### Déplacer le dossier de partage sous Windows {#windows-move}

Tant que Sioul tourne, dans sa fenêtre ou dans la zone de notification, Windows refuse de renommer ou de déplacer le dossier de partage, ou un dossier qui le contient, et dit qu’un fichier y est ouvert : Sioul surveille ses dossiers pour voir leurs changements aussitôt, et Windows ne permet aucun renommage au-dessus d’un dossier surveillé. Quittez d’abord Sioul (son icône dans la zone de notification ▸ Quitter Sioul), déplacez le dossier, puis relancez Sioul.

### Quand Sioul s’arrête : son compte rendu {#crash-report}

Quand Sioul s’arrête sur une erreur, sur n’importe quel système, il laisse un court compte rendu, et la prochaine fois que vous l’ouvrez, le Porche le dit une fois : « Sioul s’est arrêté la dernière fois. Le compte rendu est ici : … », avec **Copier le compte rendu**, qui le met en entier dans le presse-papiers pour un signalement de bogue, **Ouvrir**, et une ✕. Vous n’avez besoin ni de l’observateur d’événements du système ni de logcat.

Le compte rendu contient la version de Sioul, la page où vous étiez et l’étape où il en était, les derniers messages de Qt et l’erreur. Il ne contient aucun message, aucune adresse, aucun nom : chaque ligne est débarrassée des dossiers, des adresses, des liens, des mots entre guillemets et des longs nombres avant d’être écrite. Sioul garde les cinq plus récents, de 64 Ko chacun au plus, dans le dossier `log` de son dossier d’état :

| Système | Dossier |
| --- | --- |
| Linux | `~/.local/state/sioul/log/` ; celui du Flatpak, `~/.var/app/com.aurelienpierre.Sioul/.local/state/sioul/log/` |
| Windows | `%LOCALAPPDATA%\state\sioul\log` (collez-le dans la barre d’adresse de l’Explorateur de fichiers) |
| macOS | `~/Library/Application Support/state/sioul/log/` |
| Android | dans le stockage propre à l’application : utilisez **Copier le compte rendu** ou **Ouvrir** sur le Porche |

Une fenêtre qui ne répond plus et que vous fermez vous-même n’est pas un arrêt sur une erreur : elle ne laisse aucun compte rendu. Sous Windows, le fichier journal ci-dessous en dit plus.

**Pourquoi cela fonctionne ainsi.** Les retours d’usage de la 0.2.0 (7–8 décembre 2026) venaient d’un ordinateur sous Windows où Sioul s’arrêtait sans que rien ne dise pourquoi, hors de l’observateur d’événements. Un compte rendu nommé dans Sioul même, avec les mots à copier dans un signalement de bogue, ne vous demande rien de plus. Ses lignes sont nettoyées avant d’atteindre le disque, et non après, pour qu’un compte rendu puisse être envoyé tel quel.

### Quand Sioul se fige ou s’arrête sous Windows {#windows-log}

Sioul écrit ce qu’il dit de son propre fonctionnement dans un fichier texte simple : `%LOCALAPPDATA%\state\sioul\log\sioul.log` (collez cette ligne dans la barre d’adresse de l’Explorateur de fichiers). On y trouve ce que Sioul n’a pas pu faire, les verrous qu’il a attendus, l’affichage graphique qu’il utilise et l’heure de son démarrage ; jamais le texte d’un message, un mot de passe ou une clé. Au-delà d’un mégaoctet, les lignes les plus anciennes passent dans `sioul.old.log` au démarrage suivant. Il est écrit en UTF-8, et marqué comme tel : le Bloc-notes montre ses accents comme ils sont écrits ; dans PowerShell, lisez-le avec `Get-Content -Encoding UTF8`, sinon un dossier nommé « Messages envoyés » s’affiche « Messages envoyÃ©s ». Quand vous signalez un problème, joignez ce fichier.

Pour qu’il en dise plus dans ce fichier pour un signalement, fermez Sioul (son icône dans la zone de notification ▸ Quitter Sioul), puis lancez-le depuis PowerShell avec ce qu’il doit dire :

```powershell
$env:SIOUL_STORE_COUNTS = "1"                           # chaque seconde, ce qu’a pris la lecture de ses fichiers, et où
$env:QT_LOGGING_RULES = "qml.info=true;js=false;qt.scenegraph.general=true;qt.rhi.general=true"    # les lignes de la fenêtre elle-même (qml:), jamais celles des pages web (js:)
& "$env:LOCALAPPDATA\Programs\Sioul\sioul-app.exe"
```

Chaque ligne va dans `sioul.log`, celles de la fenêtre (`qml:`) aussi ; les lignes de console des pages web (`js:` : pages de connexion, sites capturés) restent dehors, comme sans ces réglages. Lancé avec sa sortie d’erreur envoyée dans un fichier à vous (`2> sioul-err.txt`, ou `Start-Process … -RedirectStandardError`), Sioul écrit là plutôt que dans `sioul.log`, les lignes de la fenêtre comprises. Un fichier nouveau ou vide reçoit lui aussi la marque UTF-8 : le Bloc-notes et `Get-Content` montrent ses accents tels qu’ils sont écrits ; un fichier qui contient déjà des lignes (`2>>`) ne la reçoit pas : lisez-le avec `Get-Content -Encoding UTF8`.

Les rapports d’erreur de Windows restent actifs pour Sioul (ils ne gardent aucune copie du tas de sa mémoire). Pour une fenêtre qui ne répond plus : Gestionnaire des tâches ▸ Détails ▸ clic droit sur `sioul-app.exe` ▸ Créer un fichier de vidage, avant de l’arrêter. Un vidage contient ce que Sioul avait en mémoire, vos messages compris : gardez-le sur votre ordinateur. Chaque version publie les symboles de débogage des programmes à côté de son installateur (`sioul-…-windows-symbols.zip`), qui rendent un vidage lisible.

Un second démarrage de Sioul ramène la fenêtre ouverte au premier plan et s’arrête, comme sous Linux et macOS.

## Pas encore vérifié {#not-checked-yet}

À essayer, et bienvenu dans les [tickets GitHub](https://github.com/aurelienpierre/sioul/issues) une fois essayé :

- Une synchronisation complète de tâches avec étapes, attentes et liens sur Fastmail, iCloud, ou Baïkal réglé sur Basic (le Nextcloud de Murena est utilisé chaque jour) ; les catégories de contacts et les listes créées ou renommées, sur tout serveur.
- Des attentes changées sur Android par DAVx⁵, pour confirmer ce que dit son code ; ce que gardent Thunderbird et les applications d’Apple.
- Une invitation acceptée sur un serveur qui envoie lui-même les invitations (Nextcloud, Google, iCloud).
- Inviter des personnes depuis un agenda sur Nextcloud, et sur Google : qui a envoyé l’invitation, et qu’elle est arrivée une fois.
- Partager un agenda et vos disponibilités sur un vrai Nextcloud (deux utilisateurs, et un second Nextcloud) et chez Google, le lien public des heures prises de Google compris.
- L’événement d’un enfant dont on se charge : sa copie chez Google et sur Nextcloud, et l’invitation à laquelle on répond depuis Google Agenda, Outlook et Nextcloud.
- Google lui-même, et GitHub lui-même (par son extension).
- Une clé de sécurité dans d’autres sites (GitHub, Google), et sous Windows et macOS ; un appel avec le micro et la caméra, et leur changement pendant un vrai appel sur Jitsi, Google Meet ou Teams ; un PDF montré par un site.
- Un site qui garde sa connexion dans sa page, comme Discord, qui reste connecté après la fermeture de Sioul.
- Bitwarden sur votre propre serveur ou Vaultwarden.
- macOS, lancé par une personne ; Windows au-delà des extensions.
- Le courrier scanné dans le Flatpak ; Proton Mail Bridge ; Claude Desktop sous macOS.
