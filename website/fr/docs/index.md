---
title: Des démarches qui s’adaptent à vous
description: "Sioul est un environnement administratif personnel, sensible au trauma et conçu à partir de la recherche pour les personnes à qui l’administratif coûte le plus : les personnes neuroatypiques, celles que touchent un TSPT ou un traumatisme, une EM/SFC, un covid long, un trouble des conduites alimentaires ou l’anxiété administrative, et toute personne dont l’énergie ou la pensée est limitée. Il ajuste les exigences du travail, des institutions et de l’argent à ce qu’une personne peut donner (l’attention, l’énergie, la santé et le repos d’abord), lui laisse décider de ce qui peut la joindre et quand, et garde les liens entre les courriels, les tâches, les rendez-vous, les papiers et les paiements. Un logiciel libre, sur vos propres appareils, conçu comme un acte de soin, à partir de la recherche."
---

# Sioul {#sioul}

*Sioul* [siwl] veut dire calme, paisible, silencieux, en breton.

**La plupart des logiciels attendent des gens qu’ils s’adaptent à eux. Sioul adapte les exigences du monde à la personne.**

La vie administrative moderne suppose quelqu’un de toujours disponible et toujours en pleine forme. Sioul part au contraire de ce que vous pouvez donner aujourd’hui, votre attention, votre énergie, votre santé et votre repos, et y ajuste le travail, les institutions et l’argent.

<div class="sioul-download" markdown>
**Télécharger Sioul**, la dernière version :
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-windows-setup.exe">Windows</a>
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-macos-universal.dmg">macOS</a>
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-x86_64.AppImage">Linux (AppImage)</a>
<a class="md-button" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul.flatpak">Linux (Flatpak)</a>
<a class="md-button md-button--primary" href="https://github.com/aurelienpierre/sioul/releases/latest/download/Sioul-android-arm64.apk">Android</a>

[Installer](guide/install.md) · [ce qui manque sur chaque système](guide/compatibility.md#systems) · [toutes les versions et leurs notes](https://github.com/aurelienpierre/sioul/releases) · [le code source sur GitHub](https://github.com/aurelienpierre/sioul). Il est jeune et change souvent.
</div>

Une lettre des impôts, la tâche qu’elle demande, le rendez-vous, le document, la personne qui l’a envoyée et le paiement forment une seule affaire. Vous n’avez pas à garder en tête ce qui les relie : Sioul le garde pour vous.

**Sioul est un environnement administratif personnel.** Il rassemble ce que la vie moderne éparpille entre les boîtes de courriel, les sites, les agendas, les listes de tâches, les fichiers et les banques, et ne met en avant que ce qui a sa place dans votre attention maintenant. Il fonctionne sur vos propres appareils.

**Ce n’est pas un écosystème : c’est une interface qui relie des standards ouverts.** Vos courriels restent sur leur serveur IMAP, vos agendas et vos tâches en CalDAV, vos contacts en CardDAV, vos fichiers en WebDAV ou sur n’importe quel disque en ligne, vos notes en Markdown, vos courriels scellés en OpenPGP, vos mots de passe dans Bitwarden, vos clés de sécurité en WebAuthn et FIDO2. Sioul les relie par les liens qu’il garde entre les choses qu’ils tiennent (un courriel, sa tâche, son rendez-vous, la personne qui a écrit ; depuis n’importe laquelle, **Les voir tous** ouvre le graphe de ses [liens](guide/ties.md)), et les personnes autour de vous n’y sont jamais enfermées : elles gardent leurs propres outils standard. Un parent fait venir l’emploi du temps de l’école depuis Skolengo dans un agenda CalDAV partagé avec l’autre parent, qui le lit et y ajoute avec DAVx⁵, Thunderbird ou Nextcloud, sans Sioul. Les rendez-vous de Planity deviennent un agenda et un carnet d’adresses, les tickets de GitHub une liste de tâches, de la même façon. Les filtres de courriel de Sioul trient vos courriels sur le serveur IMAP lui-même : n’importe quel autre logiciel de courriel les trouve triés. [Votre administratif reste utilisable sans Sioul](guide/without-sioul.md)

**Ce n’est pas un logiciel de productivité.** Il ne cherche pas à vous faire faire plus, répondre plus vite ou tout tenir à jour : il cherche à ce que les démarches vous demandent moins. Il est conçu comme [un acte de soin](guide/why.md#an-act-of-care).

**Pour toute personne dont les forces sont limitées ou changent d’un jour à l’autre.** Sioul est conçu, à partir d’études publiées, pour les personnes à qui l’administratif coûte le plus : les personnes neuroatypiques, celles que touchent un traumatisme, l’anxiété, une dépression ou un épuisement, une maladie qui limite l’énergie ou la pensée, et toutes celles qui connaissent l’anxiété administrative. Il ne demande aucun diagnostic et ne devine rien : vous dites ce que vous pouvez faire. [Pour qui, et pourquoi](guide/why.md#who-it-is-for)

## À l’envers {#the-other-way-round}

<div class="sioul-wide-table" markdown>

| La plupart des logiciels | Sioul |
|---|---|
| Vos obligations remplissent la journée ; vos besoins se logent où ils peuvent. | Vos besoins dessinent la journée ; le travail s’ajuste autour d’eux. |
| Chaque application décide quand elle peut vous interrompre. | Vous décidez de ce qui peut vous joindre, et quand ; le reste attend son moment. |
| Chaque type de chose a son programme, et c’est à vous de garder les liens. | Chaque pièce est reliée aux autres, et c’est Sioul qui garde les liens. |
| Une date manquée devient du travail en retard. | Le plan repart d’aujourd’hui. Rien ne devient une dette. |

</div>

**Ce ne sont pas quatre choix d’interface. Ce sont les quatre règles dont découle tout le reste de Sioul.** Les courriels, les appels, l’agenda, les tâches, la santé, les budgets et le téléphone ne sont pas des modules posés côte à côte : ce sont les quatre mêmes règles, appliquées chaque fois à un type de choses. Ils vont ensemble parce que chacun réclame la même attention, limitée : la vôtre.

## Une affaire, du début à la fin {#one-matter}

Une lettre, suivie dans ce que Sioul en fait aujourd’hui. Chaque étape mène à la page qui dit le reste. <small>Ce parcours décrit la version en développement ; ce que contient le téléchargement : [Ce qui est construit](guide/status.md).</small>

1. **Une lettre arrive.** Vous scannez une lettre de l’hôpital, ou un scanner la dépose dans le dossier de vos lettres. Sioul la lit sur votre ordinateur et, une minute ou deux plus tard, elle attend sur le Porche, votre boîte de réception pour tout ce qui demande votre attention, aux heures que vous lui avez choisies, en carte : qui l’envoie, ce qu’elle demande, « Un rendez-vous : jeudi 12 novembre à 14:15. ». Rien ne sonne. [Les lettres papier](guide/papers.md#paper-letters)
2. **Le rendez-vous, et ce qui s’y rattache.** **Dans l’agenda** ajoute le rendez-vous à votre agenda ; **Ajouter des étapes et une liste**, sur sa carte, crée la tâche qui le prépare : ses étapes (trouver les papiers, écrire les questions) et ce qu’il faut emporter. Le bus de l’aller et du retour appartient au rendez-vous : Sioul garde ce temps libre et vous dit quand partir. Le rendez-vous ouvre sa lettre, ses étapes et ses trajets, et chacun d’eux l’ouvre. [Une tâche avant un événement](guide/tasks.md#a-task-before-an-event) · [Les liens](guide/ties.md)
3. **Le travail, prévu autour de vous.** Vos repas, votre repos et votre nuit sont gardés libres d’abord, puis le temps autour du rendez-vous. Les étapes vont dans les heures de vos démarches, les jours qui ont de la place, avant le départ, une à la fois sur **Maintenant**, votre prochaine tâche, avec la raison pour laquelle elle vient maintenant. Un jour que vous dites brumeux en porte moins ; une étape pas faite à son jour passe au suivant, jamais en retard. [Les tâches](guide/tasks.md) · [Les repas et le repos](guide/health.md#meals-rest-and-sleep)
4. **La facture, rapprochée de son paiement.** La facture qui suit arrive comme une autre lettre : sa carte lit le montant et le jour, et **Un paiement…** la met dans vos budgets, attendue. Quand vous importez l’export de votre banque, Sioul reconnaît dans la ligne de la banque ce paiement, d’abord par une référence commune, puis par le montant, le jour et le bénéficiaire, et la lettre reste à côté de la ligne de la banque. [La carte d’une lettre](guide/papers.md#the-card) · [Les budgets](guide/budgets.md)

<figure markdown="span">
  [![La journée : Aujourd’hui, ◂ et ▸ à côté de sa date, puis Agendas, Tous les domaines et Afficher ; une phrase sur ce qui vient ensuite, et une question de l’agenda de Léa, « Qui s’en charge ? », avec Moi, Sam et Plus tard. En dessous, une colonne d’heures sous une légende pour le travail et vos démarches : les repas, une tâche faite ce matin, un événement, une ligne à l’heure actuelle, les étapes de l’après-midi à leurs horaires à côté d’un créneau de Sam, puis « Gardé libre, si des étapes prennent plus longtemps », « Du temps pour vous » et la répétition de la chorale du soir.](assets/screens/fr/tasks-day.png){ loading=lazy }](assets/screens/fr/tasks-day.png "Ouvrir l’image en grand")
  <figcaption>La journée : les repas et les événements d’abord, les étapes dans la place qui reste.</figcaption>
</figure>

## Les règles : l’automatisation à travers vos standards {#rules}

Les liens ci-dessus, Sioul les garde, et ce sont eux qui relient vos standards. Les règles sont l’automatisation par-dessus : une règle dit en une phrase ce que Sioul fait de lui-même quand quelque chose arrive. Un appel manqué d’une personne que vous connaissez devient une tâche, « Rappeler … », faite d’elle-même une fois que vous vous êtes parlé. Une facture qui arrive crée une tâche pour la payer. Les courriels des impôts rejoignent leur projet en arrivant. Certains liens ne demandent aucune règle : la fiche d’un contact liste, en liens, chaque courriel que cette personne vous a envoyé, quand quelque chose prouve qu’il vient d’elle. Les règles tournent sur vos propres appareils, votre téléphone triant pendant que votre ordinateur dort, sans serveur de notre part et sans inscription ; ce qui voyage entre vos appareils est d’abord scellé. Les règles partent des courriels, des appels, des textos et des lettres papier, des tâches, des rendez-vous, des notes, des contacts et des papiers, des signets et des projets, des mouvements d’argent, des factures, des contrats et des fournitures, de vos sites et des moments de votre journée : elles agissent à travers les standards qui tiennent ces choses, et chaque chose reste à sa place. Nous n’avons pas fait le tour des autres logiciels ; parmi ceux que nous connaissons, aucun n’agit ainsi à travers les choses de votre administratif. Les règles ont leur propre place, à côté de Comptes et Paramètres, au pied des places. Ce dont une règle peut partir, ce qu’elle peut vérifier et faire, et comment ce qu’elle a fait se reprend : [Les règles d’un coup d’œil](guide/rules.md#at-a-glance).

## Les mots de Sioul {#sioul-s-words}

Sioul nomme ses endroits avec des mots à lui, choisis pour dire à quoi chacun sert. Ceux que vous rencontrez d’abord, chacun avec un mot ordinaire :

- le **Porche** : votre boîte de réception pour tout ce qui demande votre attention ;
- **Maintenant** : votre prochaine tâche, et pourquoi ;
- **Ce qui vous joint** : vos règles de notifications et d’interruptions ;
- **Temps libre** : du temps pour vous, pris maintenant ; **Pause** : tout arrêté un moment, pour un moment de trop ;
- **Liens** : les liens entre les choses qui vont ensemble.

Tous, avec ce que chacun fait : [Les mots de Sioul](guide/glossary.md).

## Où il en est {#where-it-stands}

Sioul est jeune et change souvent ; il sert tous les jours. Ce guide décrit la version en développement, en avance sur la dernière version publiée : [ce qui est construit, ce que contient la dernière version, et jusqu’où chaque partie a été essayée](guide/status.md). Des paquets pour Windows, macOS (puces Apple et Intel), Linux (AppImage et Flatpak) et Android (téléphones et tablettes 64 bits, Android 9 et suivants) sont sur [la page des versions](https://github.com/aurelienpierre/sioul/releases/latest) ([Installer](guide/install.md)) : construits et testés par GitHub, utilisés chaque jour sur Linux et sur un téléphone Android, encore peu essayés ailleurs.

Il est fait par une seule personne, au grand jour : aucune assistance n’est promise. Les questions et les signalements sont les bienvenus dans les [tickets GitHub](https://github.com/aurelienpierre/sioul/issues).

## Par où commencer {#where-to-start}

Partez de ce que vous voulez faire : [Que voulez-vous faire ?](guide/find-your-way.md) mène chaque besoin, de vos courriels et votre agenda réunis aux démarches de plusieurs personnes, aux pages qui disent comment faire.

Vous découvrez Sioul ? [Pour commencer](guide/getting-started.md) met en place la base en six étapes et parcourt une première journée calme avec elle, et [Aller plus loin](guide/going-further.md) la prolonge. Pas à pas :

1. [Installez Sioul](guide/install.md).
2. [Commencez](guide/getting-started.md) : une adresse de courriel, votre agenda et vos tâches ; [La fenêtre et les connexions](guide/first-steps.md) donne la connexion de chaque fournisseur.
3. [Réglez vos heures](guide/hours.md), pour que le travail, les démarches et le repos aient chacun leur temps.
4. [Voyez ce qui vous joint, et quand](guide/notifications.md), dit en phrases, et changez ce qui ne vous convient pas.
5. Lisez ensuite la page sur [le Porche](guide/porch.md), où les nouveaux courriels attendent.

Ou trouvez la page de ce que vous faites :

- [Les parents](guide/for-parents.md) : les agendas de vos enfants, l’emploi du temps de l’école, un adulte pour chaque événement, et deux maisons.
- [Les consultants et indépendants](guide/clients.md) : un projet par client, le temps compté pendant le travail, la facture faite de ce temps.
- [Les développeurs](guide/for-developers.md) : les tickets de GitHub en tâches, ses courriels liés à elles, vos notes à côté.
- [Le coworking](guide/for-coworking.md) : vos heures occupées partagées avec l’espace, jamais ce qui les remplit.
- [Les esthéticiennes](guide/for-beauticians.md) : les rendez-vous d’un salon Planity, votre stock, les cartes cadeaux vendues par courriel.
- [Les artisans et artistes](guide/for-makers.md) : les matières et les emballages comptés, l’envoi de chaque vente en tâche, les jours de marché.
- [Les soignants](guide/for-health-professionals.md) : votre propre administratif, et ce que Sioul ne garde pas.

## Pour aller plus loin {#read-further}

- **[Pourquoi Sioul fonctionne ainsi](guide/why.md)** : ce qui passe et quand, vos appareils qui suivent les mêmes règles, un filtre qui apprend ce qui peut attendre, vos courriers de retour dans vos courriels, scellés ; la journée autour de vos besoins ; les liens que Sioul garde ; vos proches ; travailler à son compte ; un acte de soin.
- **[Fondé sur la recherche, et sur des refus](guide/research.md)** : six résultats et les règles qu’ils donnent, et ce que Sioul refuse.
- **[Comment Sioul est construit](guide/how-it-is-built.md)** : aucun serveur à faire tourner, le téléphone qui fait le travail qui ne s’arrête jamais, une seule configuration pour tous les appareils, et des courriels triés sur le serveur pour tous les logiciels de messagerie.
- **[Votre administratif reste utilisable sans Sioul](guide/without-sioul.md)** : des protocoles et des fichiers standard ; ce que Sioul y ajoute reste lisible en texte simple.
- **[Vie privée et sécurité](guide/privacy-security.md)** et **[Un plan de sécurité qu’on peut tenir](guide/security-plan.md)**.
- **[Côté technique](guide/technical.md)** : la sécurité par défaut, la vérification des courriels, le filtre à indésirables, OpenPGP et les clés de sécurité, le chiffrement du partage, les normes.
- **Pour qui développe** : [les notes de conception, l’architecture, et comment construire et tester (en anglais)](https://sioul.aurelienpierre.com/dev/index.html).

Vos agendas, contacts et tâches Google peuvent venir aussi. Si vous vous connectez avec votre compte Google, Sioul les lit et les écrit, seulement pour les montrer à côté du reste de vos démarches et pour enregistrer les changements que vous faites dans Sioul, et en garde une copie sur votre appareil. Rien ne part chez le développeur. Ce qu’il lit, où il le garde, et comment lui retirer l’accès : [politique de confidentialité](privacy.md#google-calendars-contacts-and-tasks).
