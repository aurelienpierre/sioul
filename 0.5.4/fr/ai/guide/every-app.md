
# Sans Sioul : toutes les applications qui lisent ce que vous gardez {#every-app}

*Cette page répond à : quelle application, sur quel système, ouvre ce que Sioul garde, et peut-elle le modifier sans risque ?* Ce que Sioul demande aux serveurs et aux programmes : [Fonctionne avec](compatibility.md). Ce qui reste utilisable sans Sioul, et le moyen d’en sortir : [Votre administratif reste utilisable sans Sioul](without-sioul.md).

**Sioul n’est pas un écosystème.** C’est une interface qui relie des standards ouverts : IMAP et SMTP pour le courriel, CalDAV et CardDAV pour les agendas, les tâches et les contacts, WebDAV pour les fichiers, Markdown pour les notes, OpenPGP pour le courriel chiffré, Bitwarden pour les mots de passe, FIDO2 et WebAuthn pour les clés de sécurité, PDF et Factur-X pour les factures. Ce que Sioul ajoute, ce sont les liens qu’il garde entre vos choses (ce message concerne cette tâche, qui prépare ce rendez-vous, avec cette personne), et des règles qui agissent d’un standard à l’autre quand quelque chose arrive. Vos choses elles-mêmes restent à leur place standard.

Ainsi **personne autour de vous n’est jamais enfermé dans Sioul**, et vous non plus :

- L’emploi du temps d’un établissement scolaire qu’une extension apporte dans un agenda CalDAV à vous est un agenda ordinaire sur votre serveur. L’autre parent le lit, et y écrit si vous le lui permettez, avec l’agenda de son propre téléphone grâce à DAVx⁵, avec Thunderbird, ou dans la page web de Nextcloud. Il en va de même pour les réservations d’un salon, ou pour les tickets qu’une extension apporte de GitHub dans une liste de tâches à vous.
- Quand Sioul range vos courriels dans des dossiers, il le fait sur votre serveur IMAP : tout autre logiciel de courriel sur le même compte les trouve rangés de la même façon.
- Vos notes sont des fichiers Markdown dans un dossier que vous avez choisi : Obsidian, Nextcloud Notes ou n’importe quel éditeur de texte les ouvrent, sur tous les systèmes.

## Qui ouvre quoi {#who-opens-what}

**Lit et modifie** : on peut les modifier là sans risque. **Lecture seule** : il les lit ; une modification enregistrée là peut perdre ce que Sioul a ajouté (voir [Bon à savoir](#good-to-know)). **Non** : rien ne l’ouvre sur ce système sans Sioul.

| Quoi | Standard | Windows | Linux | macOS | iPhone, iPad | Android |
|---|---|---|---|---|---|---|
| Courriels, leurs dossiers et leurs marques, ce que vos filtres ont rangé | IMAP, SMTP | Lit et modifie : Thunderbird, Outlook, eM Client | Lit et modifie : Thunderbird, Evolution, KMail, Geary | Lit et modifie : Apple Mail, Thunderbird, Outlook | Lit et modifie : Apple Mail, Outlook | Lit et modifie : Thunderbird, FairEmail, l’application de courriel du téléphone |
| Agenda (événements) | CalDAV, iCalendar | Lit et modifie : Thunderbird, l’Agenda de Nextcloud dans un navigateur. Lecture seule : Outlook classique avec le module CalDav Synchronizer. Non : le nouvel Outlook, qui n’a pas CalDAV | Lit et modifie : Thunderbird, Evolution, Agenda de GNOME, Nextcloud. Lecture seule : KOrganizer, Kontact, Merkuro | Lecture seule : Calendrier d’Apple, tant qu’il n’est pas essayé. Lit et modifie : Thunderbird, Nextcloud | Lecture seule : Calendrier d’Apple, tant qu’il n’est pas essayé | Lit et modifie : DAVx⁵ avec n’importe quelle application d’agenda (Etar, Fossify Calendar, celle du téléphone) |
| Tâches | CalDAV, iCalendar | Lit et modifie : Thunderbird, les Tâches de Nextcloud | Lit et modifie : Thunderbird, Evolution, Nextcloud. Lecture seule : KOrganizer | Lecture seule : Rappels d’Apple, tant qu’ils ne sont pas essayés. Lit et modifie : Thunderbird, Nextcloud | Lecture seule : Rappels d’Apple, tant qu’ils ne sont pas essayés | Lit et modifie : Tasks.org, OpenTasks et jtx Board par DAVx⁵, Tasks.org seul |
| Contacts | CardDAV, vCard | Lit et modifie : Thunderbird. Non : le nouvel Outlook | Lit et modifie : Thunderbird. Lecture seule, tant que non vérifiés : Evolution, Contacts de GNOME, KAddressBook | Lit et modifie : Contacts d’Apple (les horaires d’un bureau pas encore vérifiés) | Lit et modifie : Contacts (de même) | Lit et modifie : les contacts du téléphone par DAVx⁵ |
| Notes | fichiers Markdown | Lit et modifie : Obsidian, n’importe quel éditeur de texte | de même | de même | Lit et modifie : Obsidian, Nextcloud Notes | Lit et modifie : Obsidian, Nextcloud Notes, Markor |
| Papiers, courriers papier et leurs numérisations | PDF, images, dans vos dossiers | Lit et modifie : n’importe quel gestionnaire de fichiers, lecteur PDF ou visionneuse d’images | de même | de même | de même, une fois le dossier synchronisé | de même, une fois le dossier dans le stockage partagé du téléphone |
| Factures que vous émettez | PDF/A-3 portant Factur-X (EN 16931) | Lecture seule : n’importe quel lecteur PDF ; les outils comptables qui importent Factur-X | de même | de même | de même | de même |
| Mots de passe | Bitwarden | Lit et modifie : les applications et extensions de navigateur de Bitwarden (Sioul ne fait que lire votre coffre) | de même | de même | de même | de même |
| Clés de chiffrement et courriels chiffrés | OpenPGP, PGP/MIME | Lit et modifie : GnuPG, Kleopatra, Thunderbird | Lit et modifie : GnuPG, Kleopatra, Thunderbird | Lit et modifie : GnuPG, Thunderbird | pas encore vérifié | Lit et modifie : OpenKeychain, qui n’est plus développé |
| Clés de sécurité | carte OpenPGP, FIDO2 | GnuPG utilise la même clé | de même | de même | — | OpenKeychain |
| SMS | les messages du téléphone | Lecture seule : après `sioul texts export` | de même | de même | Non | Lit et modifie : votre application de messages |
| Ce que seul Sioul garde : les listes de vos papiers et courriers, les favoris, les budgets et l’argent, les dossiers des clients et des patients, les projets, le temps, les réglages | fichiers texte (TOML, Markdown), scellés sur le disque | Lecture seule : après `sioul store export` ([plus bas](#leaving-with-everything)), dans un éditeur de texte, un tableur ou un lecteur SQLite | de même | de même | Non | Non |

Chaque application ci-dessus a été vérifiée de l’une de trois façons, dites application par application plus bas : **code source lu** (ce qu’elle garde des lignes de Sioul, lu dans son code publié), **documentation lue** (celle de l’éditeur ou du protocole, pour une application fermée ou dont le code n’a pas été lu), ou **essayée avec Sioul** (utilisée avec Sioul sur un vrai compte ou un vrai appareil). Une application vérifiée seulement par sa documentation n’est jamais dite garder les lignes de Sioul.

### Comment chaque application a été vérifiée {#how-each-app-was-checked}

| Application | Comment elle a été vérifiée |
|---|---|
| Thunderbird (agenda, tâches, contacts) | code source lu, le 5 décembre 2026 |
| Evolution, Agenda de GNOME (agenda, tâches) | code source lu (la partie agenda d’evolution-data-server), le 5 décembre 2026 |
| KOrganizer, Kontact, Merkuro | code source lu (KCalendarCore), le 5 décembre 2026 |
| Agenda et Tâches de Nextcloud | code source lu, le 6 octobre et le 26 novembre 2026 |
| DAVx⁵, avec OpenTasks, jtx Board, Etar et Fossify Calendar ; Tasks.org | code source lu, le 5 décembre 2026 |
| Outlook classique avec CalDav Synchronizer | code source du module lu, le 5 décembre 2026 (Outlook lui-même est fermé) |
| Le nouvel Outlook | documentation de Microsoft sur les comptes qu’il prend en charge lue, le 5 décembre 2026 : IMAP, ni CalDAV ni CardDAV |
| Calendrier, Rappels, Contacts et Mail d’Apple | code fermé : le guide de l’iPhone d’Apple lu (un iPhone ajoute des comptes CalDAV et CardDAV) ; rien ne dit ce qu’ils gardent des lignes de Sioul, ils sont donc dits « lecture seule » tant qu’ils ne sont pas essayés |
| Les carnets d’adresses d’Evolution, de Contacts de GNOME et de KAddressBook | non lus : ils suivent la norme vCard, et sont dits « lecture seule » tant qu’ils ne sont pas vérifiés |
| Les logiciels de courriel (Thunderbird, Outlook, eM Client, Evolution, KMail, Geary, Apple Mail, FairEmail, celui de votre téléphone) | les normes IMAP et SMTP qu’ils mettent en œuvre ; leur code non lu. La documentation d’eM Client non lue non plus |
| Obsidian, Nextcloud Notes, Markor | les notes de Sioul testées sur des fichiers écrits comme Obsidian et Nextcloud Notes les écrivent ; la page de téléchargement d’Obsidian lue pour ses systèmes |
| Bitwarden | essayé avec Sioul : un vrai coffre, lu chaque jour depuis le 6 octobre 2026 ; la page de téléchargement de Bitwarden lue pour ses applications |
| GnuPG | essayé avec Sioul : clés et courriels chiffrés dans les deux sens, GnuPG 2.4 ; une YubiKey 5 sous Linux, le 8 octobre 2026 |
| Kleopatra, OpenKeychain | non essayés : ils suivent la même norme OpenPGP ; l’avis d’OpenKeychain lu (plus développé) |
| SMS Backup & Restore, DB Browser for SQLite, les tableurs | non essayés : ils lisent les formats qu’écrivent les commandes d’export de Sioul, que les tests de Sioul vérifient |

En dehors des essais indiqués plus haut, les applications de ce tableau n’ont pas été essayées avec Sioul, et aucune sur chacun des systèmes cités ; ce qui est essayé avec un vrai service ou appareil, partie par partie, est sur la [page d’état](status.md).

## Bon à savoir {#good-to-know}

Sioul écrit quelques lignes à lui dans vos événements, vos tâches et vos fiches (leur nom commence par `X-SIOUL-`) : le temps gardé autour d’un rendez-vous, le projet d’une tâche, les liens vers un message ou une note, un rappel que vous avez choisi, les horaires d’ouverture d’un bureau. Le standard des agendas demande à chaque logiciel de garder les lignes qu’il ne connaît pas, et la plupart le font. Un autre logiciel montre un événement ou une tâche ordinaire, avec son heure, son titre et son lieu. Quand un autre logiciel enregistre un élément, voici ce que cela peut coûter :

- **Sur un téléphone Android, avec DAVx⁵** : les lignes de Sioul sont gardées, et DAVx⁵ n’écrit jamais par-dessus une copie plus récente sur votre serveur. Trois choses les perdent tout de même. Modifier « cet événement et les suivants » d’un événement répété dans l’application d’agenda crée un nouvel événement, sans les lignes de Sioul. Modifier une tâche dans jtx Board efface le lien de la tâche vers une fiche de contact. Une deuxième ligne de catégories sur un événement est perdue.
- **Thunderbird** garde une ligne de chaque type : un élément qui a plusieurs liens n’en garde qu’un une fois enregistré par Thunderbird. Sa version de développement les garde tous depuis novembre 2026.
- **KOrganizer, Kontact et Merkuro** fusionnent plusieurs lignes d’un même type en une seule : lecture seule pour les éléments qui ont des liens.
- **Outlook avec CalDav Synchronizer** réécrit un élément à partir des seuls champs d’Outlook : tout ce que Sioul a ajouté disparaît à sa première modification. Choisissez son réglage à sens unique (du serveur vers Outlook).
- **Calendrier, Rappels et Contacts d’Apple** : pas encore connus. Lisez librement ; modifiez plutôt les éléments de Sioul ailleurs tant qu’ils ne sont pas essayés.

Dans tous les cas, votre événement, votre tâche ou votre fiche reste entier : son heure, son titre, son lieu, ses notes et ses personnes. Seul ce que Sioul a ajouté peut se perdre.

## Partir avec tout {#leaving-with-everything}

L’essentiel de ce que vous gardez est déjà hors de Sioul :

1. **Courriels, agendas, tâches et contacts sont sur vos serveurs.** Branchez n’importe quel logiciel sur les mêmes comptes : tout y est.
2. **Notes, papiers et courriers sont des fichiers dans vos dossiers.** Gardez les dossiers.
3. **Ce que seul Sioul garde** est scellé sur le disque d’un ordinateur, pour qu’un disque perdu ou une sauvegarde entre d’autres mains ne livre rien. Écrivez-le en clair, dans un dossier vide à vous, sur un ordinateur où Sioul fonctionne :
   - `sioul store export --to <dossier>` : tout, chaque chose dans son format standard (Maildir, `.ics`, `.vcf`, TOML, JSON).
   - ajoutez `--clients` pour les dossiers de vos clients et patients : leurs notes en Markdown, leurs pièces jointes telles qu’elles sont arrivées, et leurs fiches en base SQLite et en un tableau (CSV) par type de fiche, que DB Browser for SQLite, LibreOffice ou n’importe quel tableur ouvre.
   - `sioul share export --to <dossier>` : le dossier de partage entre vos appareils, ouvert avec sa phrase de passe, même sur un ordinateur qui n’a jamais partagé.
   - `sioul texts export --to <dossier>` : vos SMS, dans le fichier que SMS Backup & Restore remet sur un téléphone.
   - `sioul invoices export` et `sioul bookmarks export <dossier>` : vos factures en tableau, vos favoris en dossiers.

**Ce qui ne tient pas encore, dit simplement :**

- Aujourd’hui, seul Sioul ouvre ses fichiers scellés. Leur format est décrit dans les notes des développeurs, et chacune de ses pièces est un standard publié (XChaCha20-Poly1305, HKDF, Argon2id), mais aucun outil courant ne le lit : écrivez-les en clair avec les commandes ci-dessus tant que Sioul fonctionne sur l’un de vos ordinateurs.
- Un téléphone n’a pas de ligne de commande : sur un téléphone seul, ce que seul Sioul garde s’atteint par Sioul. Vos courriels, agendas, tâches, contacts et notes ne sont pas concernés.
- Vos règles et vos filtres de courriel ne tournent que dans Sioul : un autre logiciel garde leur fichier mais ne les exécute pas.
