
# Les projets {#projects}

## En bref {#in-short}

Un projet, c’est toute affaire que vous suivez : un travail pour un client, dont le temps se facture, ou une affaire à vous, comme le logement, la santé, une déclaration d’impôts ou un voyage. Sa page rassemble ce qui lui appartient : ses tâches, ses événements, ses courriels, ses notes, le temps que vous y avez passé et ses factures, sur une ligne de temps, avec d’abord ce qui vient. À l’arrivée des courriels, Sioul les range là selon les règles que vous donnez au projet, après avoir vérifié qui les envoie. La liste des projets est un seul fichier lisible sur votre appareil, parmi les propres listes de Sioul.

<figure markdown="span">
  [![La page Projets : Chercher et Filtres au-dessus de trois projets à gauche, chacun avec son ⋮ : Médiathèque des Fougère…, choisi (« Médiathèque des Fougères · 5 tâ… »), Concert d’hiver (« une tâche ouverte ») et Impôt sur le revenu 2026 (« En attente · 3 tâches ouvertes »). Le premier est ouvert à droite, avec Modifier et ⋮ : sous son titre, Médiathèque des Fougères — site web, « Pour un client · Médiathèque des Fougères · 55,00 € de l’heure » ; Où en sont les choses, sa Prochaine étape « Esquisser deux mises en page pour l’accueil », En attente de « Facturer la médiathèque pour l’étape maquette · Attend « Envoyer la maquette à Iris ». », Prochaine date « Facturer la médiathèque pour l’étape maquette · Date demandée », avec son jour ; « Ses autres notes et fichiers (2) », replié ; Tableau, Liste, Gantt, Noter du temps et Faire la facture ; « 5 tâches ouvertes, 2 faites », puis le temps noté et le temps à facturer, avec son montant ; le lien Gardé des agents d’IA ; « Fiche client : Une entreprise · France · 904 123 452 · compta@fougeres.example.com », avec Fiche client… ; « Les courriels qui arrivent ici tout seuls », replié ; Factures, nº 2026-001 avec son jour et 990 €, Payée cochée, avec Imprimer à nouveau ; Sur une ligne de temps, À venir : « Facturer la médiathèque pour l’étape maquette » et son jour ; en bas, Ajouter, Lier à…, Liens avec 24, et Supprimer grisé.](../assets/screens/fr/projects.png){ loading=lazy }](../assets/screens/fr/projects.png "Ouvrir l’image en grand")
  <figcaption>Un projet : ce qui vient, puis ce qui s’est passé.</figcaption>
</figure>

## Protégé par défaut {#what-is-protected}

- **Les courriels sont vérifiés avant d’être rangés.** À leur arrivée, un courriel falsifié (son domaine dit ne pas l’avoir envoyé), ou un courriel qui emprunte un nom connu, est mis de côté d’abord, et jamais rangé dans un projet, même quand son adresse ressemble à celle de votre client. La page du projet vérifie ses courriels de la même façon chaque fois qu’elle les montre, comme ce qu’un agent IA lit du projet : un tel courriel n’apparaît jamais sur sa ligne du temps, pas plus qu’une conversation que seul un tel courriel y rattache.
- **Un courriel qui échoue aux vérifications de l’expéditeur** (les deux signatures par lesquelles les serveurs se portent garants d’un expéditeur ont échoué) n’est jamais rangé par une règle sur l’adresse ou le domaine de votre client. Une règle sur des mots de l’objet, du texte ou du nom d’une pièce jointe peut encore le ranger, puisque ceux-ci ne reposent pas sur qui l’a envoyé ; sur la page du projet, il dit alors « dont l’adresse n’a pas pu être vérifiée ».
- **Chaque courriel rangé dit pourquoi il est venu** : « domaine de l’expéditeur : example.org ».
- **Vos projets sont un seul fichier lisible** sur votre appareil, parmi les propres listes de Sioul (sur un appareil qui les gardait déjà dans votre dossier de notes, elles y restent tant que vous ne les avez pas déplacées : [Où Sioul garde ses listes](sharing.md#where-sioul-keeps-its-lists)), et les courriels sont rangés sur votre appareil. Entre vos appareils, ce fichier voyage scellé par le partage de Sioul, dans **Projets et argent** : le dossier et son serveur voient que quelque chose a changé, jamais quoi ([Le partage](sharing.md)). Avant le déplacement, la synchronisation de votre dossier de notes peut le transporter à sa place.
- Il n’y a pas de serveur de Sioul, et rien de vos projets n’y va.

## Créer un projet {#making-a-project}

**Nouveau ▾ ▸ Un projet** (sur un téléphone, **+** sur la ligne de l’en-tête) ouvre la fiche d’un nouveau projet là où vous êtes, son **Nom** d’abord ; Entrée, ou quitter la fiche avec un nom, le crée. **À quoi il sert** est une pastille sous le nom, le reste est sous **+ Détail**, et chaque chose se change sur place ensuite, avec **Annuler** :

- **Pour un client** : son temps se facture à un taux horaire. Puis : **Pour** (pour qui), **Une heure coûte** (sinon le taux de [Paramètres ▸ Factures](settings.md#invoices)), et **Factures attendues dans** : le budget où l’argent est attendu jusqu’au paiement. Quand **Pour** nomme l’un de vos [contacts](contacts.md) (son nom, ou son organisation), les factures prennent sa fiche de client quand il en a une ([Vos clients](time.md#your-clients)), sinon son adresse postale.
- Sans cela, le projet est à vous.
- **À quoi il sert** : travail, vos démarches, personnel, plusieurs ensemble ([Les heures](hours.md)). Un projet est ce que vous dites qu’il est : avoir un client ou non n’en dit rien. Les pages Projets et Temps le montrent à ces heures-là, et ses tâches y viennent sauf si elles disent les leurs. Personnel, c’est votre temps à vous : il vient dans vos heures de démarches et de loisirs. Rien de coché, il ne compte pour aucune d’elles : ses tâches viennent selon ce qu’elles disent elles-mêmes, à toute heure si elles ne disent rien, et le projet n’est listé que quand les trois cases ci-dessous sont cochées (**Tous les domaines**).
- **Où il en est** : ouvert, en attente, fermé ou archivé ([Quand un projet est terminé](#when-a-project-is-done)).
- **Une fois fini**, si vous voulez : une ligne qui dit ce qui doit être vrai à la fin (« Le nouveau bail est signé et la caution est rendue. »). Laissez-la vide quand le nom le dit déjà.
- **Note ou fichier principal**, si vous voulez : là où vit le dossier de l’affaire, une note, un fichier ou un dossier de votre dossier de notes : son chemin tapé, ou **Choisir…** parmi vos notes. Il vient en premier sur la page du projet ([Où en sont les choses](#where-things-stand)).
- Tant qu’il est **En attente**, et seulement si aucune de ses tâches ne le dit : **En attente de** (ce qu’il attend) et **À revoir le** (un jour).
- **Gardé des agents d’IA**, sur la fiche d’un nouveau projet seulement : coché, les agents n’en voient rien ([Choisir ce qu’un agent voit](ai-agent.md#choosing-what-an-agent-sees)). Ensuite, il se change dans **Paramètres ▸ Agents d’IA** seulement.

**Modifier**, en haut de la page d’un projet, ouvre sa fiche à côté de la page. **Supprimer**, sur sa fiche, enlève le projet, avec **Annuler**. Ses tâches, notes, courriels et temps restent où ils sont ; ils ne sont plus rassemblés sous lui.

## La page d’un projet {#a-projects-page}

À gauche, les projets en cours (ouverts ou en attente), avec leurs tâches ouvertes et le temps qui reste à facturer, et un mot quand l’un attend ou quand c’est le moment d’y revenir ; **État**, au-dessus de la liste, montre les autres (**Fermés**, **Archivés**), et le champ de recherche trouve n’importe quel projet par son nom ou son client, où qu’il en soit. À droite, le projet ouvert :

- **Où en sont les choses**, d’abord : ce qui doit être vrai une fois fini, la prochaine étape, ce qu’il attend, la prochaine date, et sa note ou son fichier principal ([plus bas](#where-things-stand)).
- **Sur une ligne de temps** : d’abord ce qui est **À venir** (les dates demandées de ses tâches ouvertes, les événements), puis ce qui s’est passé **Avant**, du plus récent au plus ancien : tâches faites, courriels, notes modifiées, temps noté, factures.
- **Ses tâches**, en **Tableau**, en **Liste** ou en **Gantt** : chacun ouvre la page [Tâches](tasks.md), limitée à ce projet. Le **Gantt** est celui de la page Tâches ([Liste, Tableau, Gantt](tasks.md#list-board-timeline)) : chaque tâche sur ses jours, la date demandée en petit losange.
- **Noter du temps** : une réunion, un appel, un travail fait loin du minuteur.
- **Faire la facture**, quand du temps facturable attend d’être facturé : un brouillon de ce temps s’ouvre dans l’éditeur, dans Budgets ▸ Factures, où vous le vérifiez et l’émettez. Un projet qui a déjà un brouillon retrouve ce brouillon, avec le temps noté depuis ajouté ([L’éditeur](time.md#the-editor)).
- **La fiche de son client**, sur un projet pour un client : une ligne, comme « Fiche client : Une entreprise · France · 904 123 452 », ou « Pas encore de fiche client : les factures le facturent comme une entreprise, d’après sa fiche de contact. », avec **Fiche client…** (**Faire sa fiche client…** tant qu’il n’en a pas) ([Vos clients](time.md#your-clients)).
- **Factures** : chacune ouvre son volet dans Budgets ▸ Factures, avec **Payée…**, **Écrire le courriel**, **Imprimer à nouveau** et **Avoir…** ([Le volet d’une facture émise](time.md#an-issued-invoice)). La case **Payée** à côté de chacune dit qu’elle est payée, par virement, aujourd’hui ; sur un avoir qui a de l’argent à rendre, la case dit **Remboursé**. **Imprimer à nouveau**, à côté de la case, copie le fichier émis là où vont vos factures, et l’ouvre.
- **Ouvert aux agents d’IA**, ou **Gardé des agents d’IA** : des mots qui disent si un agent d’IA que vous connectez voit le projet et ce qui lui est lié, et peut y ajouter des tâches, des notes, des liens et des brouillons. Ils mènent à la ligne du projet dans **Paramètres ▸ Agents d’IA**, où il se change ([Choisir ce qu’un agent voit](ai-agent.md#choosing-what-an-agent-sees)).
- **Ajouter** et **Lier à…**, au pied de la page : quelque chose de nouveau lié au projet, ou un lien vers ce qui existe, comme le contact du client ; **Liens**, tout ce que le projet tient et ce à quoi c’est lié ([Les liens](ties.md)). **Supprimer** y est grisé, et dit pourquoi quand on appuie dessus : un projet se ferme ou s’archive depuis son menu, et ne se supprime que depuis sa fiche.

Sur un téléphone, la liste des projets remplit l’écran, puis le projet que vous ouvrez ; **Retour** revient à la liste ([Sur un téléphone ou une tablette](first-steps.md#on-a-phone)).

## Où en sont les choses {#where-things-stand}

En haut de la page d’un projet, quelques lignes répondent à la question de qui revient à une affaire après un moment : où en étais-je ? Sioul les fait à partir de ce qui est déjà là, chaque fois que la page s’affiche : vous ne tenez aucun résumé à jour.

- **Une fois fini** : ce qui doit être vrai à la fin, comme le dit sa fiche. Rien quand vous l’avez laissé vide.
- **Prochaine étape** : la première de ses tâches que le plan propose maintenant, celle que donnerait Tâches ▸ Maintenant ([Le plan](tasks.md#the-plan)) ; un clic l’ouvre. Quand aucune ne peut commencer maintenant, « Aucune étape ne peut commencer maintenant. »
- **En attente de** : une chose qu’il attend. D’abord ses tâches : l’une qui attend une autre tâche (« Attend “Obtenir la lettre de la banque”. »), un jour (« Attend jusqu’au lundi 5 janvier. »), ou la date de son rendez-vous. Une tâche qui n’attend que la prochaine étape n’est pas nommée : la prochaine étape le dit. Quand aucune de ses tâches ne dit ce que le projet attend, ce que vous avez écrit sous **En attente de** sur sa fiche, avec **À revoir le** : à partir de ce jour, la ligne dit « C’est le moment d’y revenir. », et la ligne du projet dans la liste le dit aussi. Rien n’est en retard : ce jour est un rappel que vous vous êtes donné, pas une échéance.
- **Prochaine date** : la date la plus proche fixée de l’extérieur, une date demandée de l’une de ses tâches ou l’un de ses événements à venir.
- **Note ou fichier principal** : là où vit le dossier de l’affaire, ouvert dans Notes, ou par votre système pour un autre fichier ou un dossier ; « Introuvable sur cet appareil. » quand il n’est pas sur celui-ci. **Ses autres notes et fichiers**, repliés dessous : les fichiers que le projet nomme, et les notes qui lui sont liées.
- **En attente**, à côté de son nom et sur sa ligne : quand vous l’avez dit sur sa fiche, ou quand chacune de ses tâches ouvertes attend quelque chose.

Un projet fermé ou archivé garde **Une fois fini** et sa note ou son fichier principal ; la prochaine étape, ce qu’il attend et la prochaine date sont pour les projets en cours.

Il n’y a ni jalons, ni pourcentages, ni scores, ni graphiques d’avancement : un projet est une affaire à suivre, pas une performance à mesurer.

## Quand un projet est terminé {#when-a-project-is-done}

Un projet terminé peut être fermé, puis archivé, depuis sa page ou depuis sa ligne dans la liste : **⋮**, un clic droit, ou un appui long sur un téléphone ouvre son menu, avec **Fermer…**, **Archiver…** et **Rouvrir** selon où il en est.

- **Fermer…** demande une fois, en une phrase : le projet quitte la liste des projets en cours et attend sous **Fermés**, où vous pouvez le rouvrir. Plus aucun nouveau courriel n’y arrive tout seul (**Les courriels qui arrivent ici tout seuls**) ; ce qui est venu avant y reste lié. Quand il a des tâches ouvertes, la question dit combien, et ce qu’elles deviennent est votre choix : **Les laisser telles quelles** (choisi sauf si vous changez), **Les marquer faites**, ou **Les sortir de ce projet** (leurs autres projets restent).
- **Archiver…** le range : il quitte toutes les listes et tous les choix d’un projet (la fiche d’une tâche, Noter du temps, les lettres, **Lier à…**, les règles), et vous le trouvez par la recherche au-dessus de la liste ou sous **Archivés**. Ses fichiers et ses liens restent tels quels ; sa page les montre tels qu’ils étaient, en lecture seule, avec **Rouvrir**.
- **Rouvrir** le ramène aussitôt, ouvert, ses courriels y arrivant de nouveau tout seuls.
- **Annuler**, dans la ligne d’état, remet ce qui a été fait : le projet où il en était, et chaque tâche comme elle était.
- **Sur un appareil pas encore mis à jour** : un projet archivé s’y montre fermé, jamais ouvert.

## Les courriels qui arrivent ici tout seuls {#mail-that-comes-here-by-itself}

**Les courriels qui arrivent ici tout seuls**, sur la page du projet, déplie les façons dont les courriels viennent au projet. Chaque façon est un bloc ; un courriel vient quand un bloc correspond (« ou » entre eux), et dans un bloc chaque ligne remplie doit correspondre :

- **Son objet contient** : des mots de l’objet ;
- **Du domaine** : le domaine de l’expéditeur, ou l’un de ses sous-domaines ;
- **De l’adresse** ;
- **Son texte contient** : des mots du texte ;
- **Le nom d’une pièce jointe contient** (« devis » prend `Devis_2026.pdf`).

Un bloc montre l’objet et le domaine ; **Plus** ouvre les trois autres. Chaque valeur est une pastille : tapez-la, puis Entrée ou une virgule l’ajoute, et × la retire. Plusieurs valeurs sur une ligne : n’importe laquelle d’entre elles. Les mots se comparent entiers, sans tenir compte des majuscules ni des accents ; dans le nom d’une pièce jointe, ils se trouvent n’importe où dans le nom.

Chaque bloc est une règle de la page [Règles](rules.md), et cette fiche est une autre façon de la voir : un changement ici est un changement là-bas, dit dans la ligne d’état avec **Annuler**, et un changement là-bas se voit ici. Un bloc enregistré amène aussi les courriels des 30 derniers jours qu’il prend, chacun une fois, et dit combien. L’interrupteur du bloc éteint et rallume sa règle. Son **⋮** offre **Faire une tâche de chaque courriel…** ([plus bas](#a-task-of-each-message)), **Plus de conditions…**, qui ouvre la fiche de la règle pour ce qu’un bloc ne sait pas dire (une date, ce que Sioul reconnaît dans un courriel, « Une seule suffit »), et **Retirer**. **Une autre façon dont les courriels arrivent ici** ajoute un bloc, dont la règle naît avec sa première valeur. Une règle qui amène des courriels ici mais que la fiche ne sait pas montrer en bloc est listée sous les blocs par sa phrase, avec **Modifier dans Règles**. En bas, **Les voir comme règles** ouvre la page Règles sur les règles de ce projet.

Les règles qu’un projet avait avant la page Règles se montrent en blocs elles aussi. Le premier changement que vous faites à l’une d’elles change toutes celles de ce projet en règles de la page, d’un coup et avec un seul **Annuler**, comme le fait **Convertir** sur la page Règles ([Les anciens réglages deviennent des règles](rules.md#older-settings)).

Une réponse dans une conversation du projet va avec lui quand son expéditeur, vérifié, fait partie de cette conversation (quelqu’un qui a écrit ou reçu le courriel auquel elle répond, vous compris, ou un expéditeur que les blocs du projet nomment) ; venant de quelqu’un d’autre, elle reste dehors, et sa ligne du Porche dit « cite une conversation du projet … ». Un courriel que vous y liez à la main (**Lier à…**) va avec lui aussi : ce que vous liez reste tel que vous l’avez lié, même un courriel que les vérifications mettraient de côté. Chaque courriel rangé garde sa raison, montrée sur demande sous **Pourquoi il est ici** quand vous ouvrez le courriel depuis le Porche : « domaine de l’expéditeur : example.org ».

À leur arrivée, et chaque fois que la page du projet les montre, les courriels sont vérifiés avant qu’une règle les range ([plus haut](#what-is-protected)) : les courriels falsifiés et ceux qui empruntent un nom connu sont mis de côté d’abord, et une règle sur l’adresse ou le domaine de votre client ne range pas un courriel qui a échoué aux vérifications de l’expéditeur. Dans l’autre sens, une règle de projet l’emporte sur une marque d’indésirable : les vrais courriels de votre client ne se perdent pas parmi les indésirables, et le propre filtre à indésirables de Sioul laisse en paix les conversations d’un projet.

### Une tâche de chaque courriel {#a-task-of-each-message}

Une règle peut faire une tâche de chaque courriel qu’elle prend : l’avis de vente d’une boutique, « [New sale] Gift card 50 € », devient la tâche « Gift card 50 € » dans le projet et dans votre plan, le courriel à une pression dans ses liens, avec tout ce qu’il faut imprimer. Rien du courriel n’est copié dans la tâche.

- **Faire une tâche de chaque courriel…**, dans le ⋮ d’un bloc, ouvre la fiche d’une règle qui fait une tâche dans ce projet à partir des mêmes courriels, nommée d’après leur objet ; choisissez-y son modèle, ou nommez **Un nouveau modèle de tâche**. Depuis un courriel, **⋮ ▸ Pour les prochains courriels comme celui-ci…** ouvre l’éditeur de la règle avec son « quand » rempli d’après ce courriel ([Les règles](rules.md)).
- **Le modèle de la tâche** : son nom (« Envoyer une carte cadeau »), des mots devant son titre (« Envoyer : »), la liste où elle va (votre liste habituelle, sauf si vous en choisissez une), **la date demandée**, tant de jours travaillés après l’arrivée du courriel (3 au départ : une vente du vendredi est demandée pour le mercredi), et, pour un modèle qui les a, sa première estimation et les stocks qu’utilisera chaque tâche ([Stocks](supplies.md)), comptés comme prévus aussitôt. La fiche de la règle nomme un nouveau modèle, ou ouvre celui que la règle nomme pour le changer : son nom, ses mots, sa liste, ses jours, sa **Première estimation, en minutes** et ses **Stocks**.
- **Les jours travaillés** sont les jours qui ont des heures de travail dans votre semaine (du lundi au vendredi si vous n’en dites aucune), moins vos jours de congé : les périodes que vous avez saisies, et les jours fériés dès que leur calendrier est abonné ([Vacances et jours fériés](hours.md)). Avant cet abonnement, un jour férié compte comme un jour travaillé.
- **Une fois par courriel, sur chaque appareil** : deux de vos appareils qui reçoivent le même courriel font une seule tâche. Une tâche que vous avez supprimée n’est jamais refaite.
- **Seuls les courriels que le Porche laisse entrer** : un faux « [New sale] » ne fait aucune tâche et ne prévoit aucun stock ; par l’expéditeur, seulement les courriels dont l’expéditeur est prouvé ([plus haut](#what-is-protected)). Les courriels que vous envoyez vous-même n’en font aucune.
- **Les courriels déjà là ne font rien d’eux-mêmes** : sur la fiche de la règle, **Aussi pour ces 12 courriels, une fois chacun**, coché avant d’enregistrer, fait les leurs, une fois.
- Chaque tâche faite est dite une fois dans la ligne d’état : « « Gift card 50 € » est dans Travail, faite d’un courriel, demandée pour mercredi 25 novembre. » La règle est sous **Tâches** sur la page Règles, où vous la changez ou l’éteignez ; le bloc continue de ranger les courriels.

## Où vivent les projets {#where-projects-live}

Dans un seul fichier, `sioul-projects.toml`, parmi les propres listes de Sioul, dans `records/` du dossier de données de Sioul (`~/.local/share/sioul/records/` sous Linux) : lisible, et modifiable à la main si vous voulez. Sur un appareil qui gardait déjà les listes de Sioul dans votre dossier de notes, il reste à la racine de ce dossier tant que vous ne les avez pas déplacées ([Où Sioul garde ses listes](sharing.md#where-sioul-keeps-its-lists)). Il voyage scellé par le partage de Sioul, dans **Projets et argent** ; avant le déplacement, la synchronisation de votre dossier de notes peut le transporter à sa place ([Le partage](sharing.md)). Les notes d’un projet restent dans votre dossier de notes, et le projet les nomme par leur chemin dans ce dossier. Les tâches et les événements d’un projet portent son identifiant dans un champ standard, pour que les autres programmes d’agenda gardent le regroupement.

Si les listes de Sioul contiennent encore `sioul-cases.toml`, le nom du fichier d’avant le nom unique des projets, rien ne change : Sioul le lit et l’écrit tel quel, pour qu’un appareil pas encore mis à jour le lise aussi. Quand chacun de vos appareils a cette version, **Renommer en sioul-projects.toml**, dans les réglages de la page Notes (⚙), sous le dossier des notes, le renomme, en gardant une copie de l’ancien fichier à côté. Les liens vers un projet écrits avant l’ouvrent toujours.

## Selon vos heures {#in-quiet-time}

**Domaine**, dans l’en-tête de la page, dit son nom tant que tous les domaines se montrent, sa valeur dès que vous en cochez moins (« Loisirs »), et ouvre trois cases, **Travail**, **Démarches** et **Loisirs**, toutes cochées à toute heure : une liste ouverte exprès ne suit jamais vos heures d’elle-même. Ce que vous cochez reste sur cet appareil jusqu’à ce que vous le changiez ; **Selon vos heures**, sous les cases, rend le choix à vos heures. À côté, **État** (**En cours**, **Fermés**, **Archivés**, cochés ensemble), et l’ordre : **Dans votre ordre**, **Par nom**, **Par domaine**, **Par création** ou **Par modification** (un projet fait avant que Sioul garde ces dates n’en dit aucune, et vient à la fin). Sur un appareil dont vous avez dit pour quoi il est fait, les cases suivent cela aussi, et le **?** à côté d’elles dit ce qui attend sur vos autres appareils ([À quoi sert chaque appareil](hours.md#what-each-device-is-for)). Un projet sans rien de coché, avec un client ou non, n’appartient à aucune des trois : il ne s’affiche que quand les trois sont cochées (« Tous les domaines »), quoi que disent ses tâches. Quand les cases ne montrent aucun projet, une phrase le dit : « Aucun projet pour ce qui est coché. » Rien ne couvre la page, à aucune heure, et un projet ouvert d’ailleurs s’ouvre quelles que soient les cases. La page [Temps](time.md#in-quiet-time) partage ces cases. Voir [Les heures](hours.md).

## Pour aller plus loin {#going-further}

- **Une file sur le Porche** : **Projets montrés ici**, dans le ⚙ du Porche, donne à un projet sa propre file ([Le Porche](porch.md)).
- **Créatif et loisirs** étaient des types à part avant le 12 décembre 2026 : un projet qui disait l’un d’eux est personnel désormais, et son fichier le dit à son prochain changement ; un projet qui en combinait plusieurs garde ses autres types (« admin+leisure » devient « admin+personal », les mêmes heures). Un ancien projet de loisirs ou créatif seul vient désormais aussi dans vos heures de démarches.
- **Sur un appareil pas encore mis à jour** : un Sioul plus ancien compte encore comme travail le projet d’un client sans rien de coché. Mettez chaque appareil à jour pour avoir la même lecture partout.
- **À la main, si vous voulez** : la liste des projets est un fichier lisible, `sioul-projects.toml`, que vous pouvez modifier ; sa forme est [plus bas](#for-technical-readers).
- **Un agent d’IA que vous connectez** ([Avec un agent d’IA](ai-agent.md)) ne voit un projet que tant qu’il est ouvert : sa ligne dans **Paramètres ▸ Agents d’IA** (ou, au moment de le créer, sa nouvelle fiche). Il lit alors ce que la page du projet rassemble, les codes à usage unique, les liens de connexion, les numéros de compte et de carte masqués dans ses courriels sauf si vous les ouvrez, et peut y ajouter des tâches, des notes, des liens et des brouillons. D’un projet laissé fermé aux agents, il ne voit rien ([Choisir ce qu’un agent voit](ai-agent.md#choosing-what-an-agent-sees)). Il liste les projets en cours ; les fermés quand il le demande, les archivés seulement par leur nom ou leur identifiant, et lit où en est chacun. Il ne ferme, n’archive ou ne rouvre un projet que quand vous le lui demandez, dit dans la fenêtre avec Annuler, et n’ajoute rien à un projet fermé ou archivé. Il ne change les champs d’un projet (ce qui doit être vrai une fois fini, ce qu’il attend, le jour où y revenir, sa note principale, son nom, son client, son tarif, son budget et ce à quoi il sert) que quand vous le demandez, dit dans la fenêtre avec Annuler ; sa note principale ne peut être qu’une note qu’il peut lire.

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

Classer ses courriels à la main coûte et échoue : dans les courriels de 345 personnes, retrouver un courriel par son dossier prenait 59 secondes, par une recherche 17, et celles qui classaient le plus n’en retrouvaient pas davantage (Whittaker et al. 2011). Les courriels d’un projet y viennent donc par les règles que vous lui donnez une fois, après que Sioul a vérifié qui les envoie, et vous ne classez rien. Les supports visuels aident beaucoup de personnes autistes (Steinbrenner et al. 2020) : les tâches d’un projet peuvent se dessiner sur un Gantt quand cela aide, sans jamais y être obligées.

La liste suit vos heures comme les Courriels, puisque les rappels du travail le soir défont la récupération, et tout est à une case près : une liste sert aussi à gérer.

Revenir à une affaire après des jours d’absence coûte le plus quand son état ne vit que dans votre tête. Getting Things Done distingue un projet, un résultat qui demande plus d’une action, de sa prochaine action, et garde à portée de main ce qui le soutient (Allen 2015) ; les recommandations du W3C pour les personnes ayant des troubles cognitifs et d’apprentissage demandent qu’on sache comment commencer une tâche et ce qu’elle demande (W3C 2021). La page d’un projet répond donc d’elle-même à quatre questions, ce qui doit être vrai à la fin, la prochaine étape, ce qu’il attend et la prochaine date, et sa note principale vient en premier. Le résultat reste facultatif : pour bien des affaires, le nom le dit. Cette partie vient d’une relecture extérieure des projets de Sioul (3 décembre 2026) et n’a pas encore été essayée avec des personnes. Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 13, 21, 61 et 99.

## Comparé à d’autres applications {#compared-with-other-apps}

En octobre 2026, d’après la documentation de chaque application.

✓ documenté ; **en partie**, avec une note ; ✗ introuvable dans la documentation de l’application (pour Sioul : pas fait) ; ? pas confirmé ; — sans objet. La colonne de Sioul a été vérifiée dans son code.

| | Sioul | Trello | Asana | Notion | Nextcloud Deck | Vikunja |
|---|---|---|---|---|---|---|
| Les courriels rangés tout seuls dans le projet, selon vos règles | ✓ | en partie¹ | en partie² | ?³ | ✗⁴ | ?⁵ |
| Tableau | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Liste | ✓ | en partie⁶ | ✓ | ✓ | ✗⁷ | ✓ |
| Calendrier ou frise chronologique (Gantt) | ✓⁸ | en partie⁶ | ✓ | ✓ | en partie⁹ | ✓ |
| Des tâches qui en attendent d’autres | ✓ | ✗¹⁰ | ✓¹¹ | ✓ | ✗⁷ | ✓ |
| Le temps passé, noté sur le projet | ✓ | ✗¹⁰ | ✓¹² | ✗¹⁰ | ✗⁷ | en partie¹³ |
| Des factures faites du temps du projet | ✓ | ✗¹⁰ | ✗¹⁰ | ✗¹⁰ | ✗⁷ | ✗¹⁰ |
| Des liens dans les deux sens vers les notes, les personnes et les événements | ✓ | ? | ? | en partie¹⁴ | ? | en partie¹⁵ |
| Partagé avec d’autres personnes | en partie¹⁶ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Des tâches que d’autres applications lisent (CalDAV) | ✓ | ✗¹⁰ | ✗¹⁰ | ✗¹⁰ | en partie⁹ | ✓¹⁷ |
| Logiciel libre, sur votre appareil ou votre serveur | ✓ | ✗¹⁸ | ✗¹⁸ | ✗¹⁸ | ✓ | ✓ |

1. Vous envoyez ou transférez un courriel à l’adresse propre au tableau ; il devient une carte.
2. Depuis Gmail ou Outlook, à la main, avec le module d’Asana. Une adresse électronique propre à un projet n’a pas pu être confirmée : le centre d’aide d’Asana n’a pas pu être lu.
3. Les pages de Notion Mail n’ont pas pu être lues.
4. Absent de la documentation de Deck. Nextcloud Mail peut faire une tâche d’agenda à partir d’un courriel, à la main, et ses filtres déplacent les courriels dans des dossiers, pas dans des tableaux.
5. Absent de la page des fonctions de Vikunja.
6. Les vues Tableau (Table), Calendrier et Frise sont dans les offres Premium et Enterprise ; le Planner, sur un calendrier, dans les offres payantes.
7. Absent de la documentation d’utilisation de Deck, qui décrit des tableaux faits de piles de cartes.
8. Le bouton **Gantt** du projet ouvre le Gantt de la page Tâches, limité au projet.
9. Chaque tableau est offert en CalDAV comme une liste de tâches, en lecture seule : les cartes datées s’affichent dans l’agenda de Nextcloud (d’après le code de Deck).
10. Absent de sa documentation et de la liste de ses offres.
11. À partir de l’offre Starter.
12. À partir de l’offre Advanced, le temps estimé face au temps réel.
13. Une fonction Pro pour les installations auto-hébergées, « in private beta », absente du nuage de Vikunja.
14. Des relations dans les deux sens entre bases de données.
15. Des relations entre tâches, aussi d’un projet à l’autre (« a subtask or blocking task »).
16. Ses tâches seulement : elles peuvent être dans une liste que vous partagez sur votre serveur CalDAV, chacune assignée à des personnes ([Tâches confiées à d’autres](tasks.md#tasks-given-to-others)). Le projet lui-même, avec ses courriels, ses notes, son temps et ses factures, ne voyage qu’entre vos propres appareils.
17. Vikunja décrit son CalDAV comme « in an early alpha stage » ; en CalDAV, il n’écrit que les relations parent et enfant, pas ses relations de blocage.
18. Un service hébergé, selon ses propres conditions ; aucune licence libre n’est publiée pour lui.

D’autres en font plus pour le travail à plusieurs : chacune des autres applications ici partage un projet entier avec d’autres personnes, et les nombreuses vues et automatisations de Notion et d’Asana, comme les intégrations de Trello et d’Asana, vont bien au-delà de ce que fait Sioul. Ce que Sioul garde en un seul endroit, ce sont les courriels du client rangés tout seuls, le temps noté et les factures faites de ce temps, avec ses tâches gardées comme des tâches CalDAV standard.

??? info "Sources"
    Toutes lues le 8 octobre 2026.

    - **Trello**, la page d’Atlassian sur la création de cartes par courriel, et ses prix et offres : <https://support.atlassian.com/trello/docs/creating-cards-by-email/>, <https://trello.com/pricing>
    - **Asana**, ses prix et offres, et sa page sur les intégrations de courriel : <https://asana.com/pricing>, <https://asana.com/apps/email>
    - **Notion**, ses pages d’aide sur les vues, les tâches et dépendances, les relations et les agrégations, et ses prix : <https://www.notion.com/help/views-filters-and-sorts>, <https://www.notion.com/help/tasks-and-dependencies>, <https://www.notion.com/help/relations-and-rollups>, <https://www.notion.com/pricing>
    - **Nextcloud Deck**, son README, sa documentation d’utilisation et son code CalDAV (`lib/DAV/Calendar.php`, `CalendarObject.php`), et le manuel d’utilisation de Nextcloud Mail : <https://github.com/nextcloud/deck>, <https://deck.readthedocs.io/en/latest/User_documentation_en/>, <https://github.com/nextcloud/deck/blob/main/lib/DAV/Calendar.php>, <https://docs.nextcloud.com/server/latest/user_manual/en/groupware/mail.html>
    - **Vikunja**, sa page des fonctions et ses pages sur CalDAV et les relations entre tâches : <https://vikunja.io/features/>, <https://vikunja.io/help/caldav/>, <https://vikunja.io/help/task-relations/>

## Côté technique {#for-technical-readers}

### Le fichier {#the-file}

`sioul-projects.toml`, dans `records/` du dossier de données de Sioul (à la racine de votre dossier de notes tant que les listes de Sioul n’ont pas été déplacées) : du TOML, un `[[project]]` par projet (`id`, `title`, `kind = "project"` pour celui d’un client, `client`, `rate`, `budget`, `status` (rien pour ouvert, `waiting`, `closed` ; archivé s’écrit `status = "closed"` avec `archived = true`, pour qu’un Sioul plus ancien le lise fermé ; tout autre mot se lit ouvert), `area` pour ce à quoi il sert (`work`, `admin`, `personal`, joints par `+` ; `creative` et `leisure` se lisent `personal`), `files` pour ses notes, `ai`, et où il en est, dit à la main : `outcome`, `waiting_for`, `look_again` (un jour, `2027-01-15`) et `record`, sa note ou son fichier principal, un chemin dans le dossier de notes ; de simples textes, qu’un Sioul plus ancien garde tels quels), chacun avec ses lignes `[[project.route]]`, et ses modèles de tâche, `[[project.model]]` (`id`, `name`, `list`, `prefix`, `business_days`, `estimate`, `supplies`), qu’une règle nomme dans `makes` ([Une tâche de chaque courriel](#a-task-of-each-message)). Une tâche qu’une règle a faite porte `X-SIOUL-ORIGIN:mid:<Message-ID>`, son UID fait du projet et du courriel, et elle est liée à son courriel dans `links.toml` (`how = "made"`). Le premier nom du fichier, `sioul-cases.toml`, avec `[[case]]` et `[[case.route]]`, se lit de même et garde ses noms quand Sioul l’écrit ; le renommer vérifie que rien ne change avant d’écrire, et garde `sioul-cases.toml.before-rename`. Les tâches et les événements d’un projet portent son `id` dans `X-SIOUL-REFID` (le `REFID` de la RFC 9253 §8.3 sous le nom propre à Sioul, que les gestionnaires de comptes d’Android peuvent renvoyer ; `REFID` est lu aussi), pour que les autres programmes CalDAV gardent le regroupement.

### Comment les règles correspondent {#how-routes-match}

- `from_domains` : le domaine de l’expéditeur ou l’un de ses sous-domaines (« example.org » prend « mail.example.org », jamais « notexample.org ») ; `from_addresses` : exactes, sans tenir compte de la casse ; `subject_contains`, `text_contains` : des mots entiers, sans tenir compte de la casse ni des accents ; `attachment_contains` : n’importe où dans le nom du fichier, sans tenir compte de la casse ni des accents. Chaque liste remplie doit correspondre ; n’importe quel élément d’une liste suffit.
- Le texte est lu dans ses 6 000 premiers caractères (la partie HTML, lue comme du texte, quand la partie texte n’est qu’une ébauche).
- Les conversations suivent `In-Reply-To` et `References`, à travers les courriels que les vérifications laissent passer, de la part des seules personnes de la conversation (qui a écrit ou reçu le courriel cité, vos adresses, un expéditeur que les blocs nomment) : une réponse falsifiée, ou quiconque d’autre cite l’un de ses courriels, ne se montre pas et ne la rejoint pas ; un tel courriel dit « cite une conversation du projet… » sur le Porche, et **Lier à…** l’ouvre sur ce projet. Un courriel rangé à son arrivée est lié à son projet (`links.toml` : `mid:` ↔ `sioul:project/<id>` ; `sioul:case/<id>`, écrit avant, se lit de même), et y reste quand les règles changent ; un Message-ID que cet appareil a reçu de deux expéditeurs ne lie aucun des deux courriels (liez-le à la main avec **Lier à…**). Changer les règles d’un projet lie les courriels déjà là que ses règles sur le texte ou les pièces jointes prennent, après les mêmes vérifications.

### La sécurité, précisément {#security-precisely}

- À l’arrivée des courriels, sur le Porche, sur la page d’un projet et dans ce qu’un agent lit d’un projet, une seule fonction décide (`porch::admission`), dans l’ordre de la protection : un expéditeur bloqué reste bloqué ; les courriels falsifiés (DMARC en échec sous une politique `quarantine` ou `reject`) et ceux dont le nom affiché emprunte un nom connu sont mis de côté ; les codes à usage unique gardent leur file ; puis viennent les règles des projets. Les résultats d’authentification viennent du `Authentication-Results` de votre propre fournisseur (RFC 8601, seulement d’un `authserv-id` auquel vous faites confiance) et de la vérification que fait Sioul de chaque courriel à sa réception ([Chaque courriel vérifié](privacy-security.md#every-message-checked)).
- Les courriels non authentifiés (SPF et DKIM tous deux en échec, aucun succès DMARC, aucun sceau ARC d’un relais de confiance) sont rangés sans leur expéditeur : `from_domains` et `from_addresses` ne peuvent pas les prendre, tandis que les règles sur l’objet, le texte et les pièces jointes le peuvent encore. Un courriel sans résultats, ou dont un seul des deux échoue, garde son expéditeur : une règle sur l’expéditeur se fie alors à l’adresse telle qu’elle est écrite.
- Une règle qui correspond l’emporte sur la marque d’indésirable du fournisseur, et le propre filtre à indésirables de Sioul laisse en paix les conversations d’un projet.
- La partie **Projets et argent** du partage scelle le fichier des projets (`sioul-projects.toml`, ou `sioul-cases.toml`) avec les fichiers des fiches des clients, des budgets, de la banque, des mouvements et des contrats et, une fois les listes de Sioul déplacées, les listes des papiers et des courriers : chaque enregistrement avec XChaCha20-Poly1305, sous une clé tirée de votre phrase de passe par Argon2id (64 Mio, 3 passes) et gardée dans le trousseau de chaque appareil ([Le partage](sharing.md#what-it-protects-and-what-it-cannot-hide)).
