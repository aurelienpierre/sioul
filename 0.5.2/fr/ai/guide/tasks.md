
# Les tâches {#tasks}

## En bref {#in-short}

Un plan écrit en liste est un mur : chaque ligne est là d’un coup, et l’étape suivante doit être retrouvée à chaque fois. Sioul fait du plan des tâches qui s’attendent les unes les autres, et montre la seule étape à faire maintenant, avec sa raison. Il dispose votre journée de lui-même, autour de vos événements, de vos repas et de votre repos, dans les heures que vous gardez pour chaque type de travail, et rien n’est jamais en retard. Vous dites comment est la journée, clair, brume ou brouillard, et une journée difficile en tient moins. Vos tâches sont des tâches standard sur votre propre serveur d’agenda, que votre téléphone et vos autres programmes voient.

<figure markdown="span">
  [![La page Tâches sur « Maintenant ». En haut, les onglets Maintenant, La journée, Liste, Tableau, Gantt et Chercher ; sous eux, Nouvelle tâche, Nouvelle liste de tâches, Routines, trois choix (tous les projets, tous les types, toutes les catégories), Agendas et ⚙ ; puis « Comment est aujourd’hui ? » avec Clair, Brume et Brouillard. Au milieu, une ligne qui dit combien de temps prennent les étapes jusqu’à lundi et combien de place il reste, puis une carte, « L’étape suivante » : son titre, le projet dont elle fait partie, pourquoi elle vient maintenant, à peu près combien de temps elle prend et où vous en étiez, avec Commencer, Fait, Pas maintenant, Détails et Qu’est-ce qui rend cela difficile ? En dessous, « Ensuite » et l’étape d’après, à peu près combien de temps elle prend et ce qu’elle attend ; puis « Autres choix », replié.](../assets/screens/fr/tasks-now.png){ loading=lazy }](../assets/screens/fr/tasks-now.png "Ouvrir l’image en grand")
  <figcaption>Maintenant : une étape, pourquoi elle vient maintenant, et celle d’après.</figcaption>
</figure>

## Protégé par défaut {#what-is-protected}

- Vos tâches ne vont qu’au serveur d’agenda que vous avez choisi, toujours par une connexion chiffrée : Sioul refuse l’adresse d’un serveur qui n’est pas chiffrée.
- Votre mot de passe reste dans le trousseau de votre système, jamais dans un fichier que Sioul écrit. Avec Google, vous vous connectez sur la page de Google elle-même ; Sioul ne voit jamais votre mot de passe Google.
- Comment s’est passée chaque journée, le temps que vous avez passé et où vous en étiez restent dans des fichiers lisibles sur vos appareils. Entre vos appareils, ils voyagent scellés, par un dossier que votre propre synchronisation transporte : le dossier et son serveur voient que quelque chose a changé, jamais quoi ([Le partage](sharing.md)).
- Une liste peut vivre sur cet appareil seulement. Elle ne rejoint alors vos autres appareils que par ce partage scellé.
- Ce que vous notez sur une tâche (ce qu’elle demande, ce qu’elle apporte, comment ça s’est passé) fait partie de la tâche : c’est donc gardé sur votre serveur d’agenda, comme le reste de la tâche. Choisissez un serveur à qui vous le confiez, ou une liste gardée sur cet appareil.
- GitHub, par son extension (Paramètres ▸ Extensions), est seulement lu, avec un jeton à vous gardé dans votre trousseau : rien n’est écrit sur GitHub.
- Il n’y a pas de serveur de Sioul. Rien de vos tâches ni de vos journées ne va ailleurs que là où vous l’avez réglé.

## Maintenant {#now}

**Maintenant** montre une étape, pourquoi elle vient maintenant, et celle d’après :

- « Sa date est le 30 octobre : encore trois semaines. »
- « Elle libère deux autres étapes. »
- « Rien ne passe avant elle. »

Une étape d’une tâche plus grande dit laquelle, et, quand cette tâche prépare un rendez-vous, ce avant quoi elle vient : « Deuxième étape de « Aller chez le médecin ». Elle vient avant Bus 24, à 13:10. » Son étape suivante vient ensuite. Rien ne compte ce qui reste.

Quand plusieurs étapes se valent, Sioul en choisit une et le dit ; il ne vous laisse pas un choix à faire. Deux autres choix attendent derrière **Autres choix**. Repliés en dessous : ce qui est commencé, ce que vous pourriez faire **si vous en avez envie**, et ce qui a été fait cette semaine.

Cinq boutons : **Commencer**, **Fait**, **Pas maintenant**, **Détails** (les détails de la tâche, rien ne démarre) et **Qu’est-ce qui rend cela difficile ?**

Finir dit ce que cela a changé, une fois, dans la ligne d’état : « Fait. Cela libère : Envoyer la lettre recommandée. »

## Une nouvelle tâche {#a-new-task}

**Nouvelle tâche**, en tête de la page, ouvre à droite le formulaire complet d’une nouvelle tâche (sur un petit écran, il prend la page). **Nouveau ▾ ▸ Une tâche** fait de même où que vous soyez, tout comme **Ajouter ▾ ▸ Une tâche** sur un courriel, un événement, une note, un contact ou un projet, son titre et son lien déjà donnés.

- **Sa liste et ce à quoi elle sert viennent d’abord**, au-dessus de son titre. La liste décide qui peut voir la tâche, puisqu’une liste peut être partagée avec des collègues ou la famille : elle se choisit avant que rien ne s’écrive. Ce à quoi elle sert, **Pour** (travail, vos démarches, loisirs : voir [Heures](hours.md)), est coché d’avance, et une courte ligne le dit : vos heures choisissent, dans ce à quoi sert la liste. Une liste pour le travail et vos démarches, pendant vos heures de travail, donne le travail ; une liste personnelle le soir donne les loisirs ; une liste qui ne sert à rien de ce pour quoi sont les heures donne le sien (une liste de travail le soir : le travail). Choisir une autre liste les coche à nouveau, jusqu’à ce que vous cochiez une case vous-même. Une tâche créée depuis un projet, ou avec des étiquettes, qui disent déjà à quoi elle sert (un projet dit pour le travail, par exemple) n’est pas cochée par-dessus : elle les suit, et la ligne le dit. Les cases marchent tout de suite, avant que la tâche soit créée. Sans liste ni heures encore, rien n’est coché, et la tâche suit ses étiquettes.
- Dans le ⚙ de Tâches, **Les nouvelles tâches vont dans** règle la liste sur laquelle s’ouvre le formulaire (les nouvelles tâches des agents d’IA y vont aussi), et **Ce à quoi sert une nouvelle tâche** choisit entre *Selon les heures, dans ce que permet sa liste* et *Selon sa liste*, tout le domaine de la liste quelle que soit l’heure.
- Tous les autres champs sont là d’un coup : les dates, le temps qu’elle prend, ce qu’elle attend, le temps avant et après, ce qu’elle demande et ce qu’elle apporte, les notes.
- La tâche est créée dès qu’elle a un titre : Entrée, ou un autre champ. Ensuite, chaque champ est gardé au fur et à mesure, comme pour toute tâche.
- Fermer le formulaire garde ce que vous avez tapé : avec un titre, la tâche est créée ; sans titre, rien ne l’est. Une tâche créée par erreur se supprime comme une autre, avec **Annuler**.

**Nouvelle liste de tâches…**, le bouton à côté de **Nouvelle tâche**, crée une liste pour les tâches là où vous le choisissez : sur l’un de vos serveurs, ou seulement sur cet appareil. C’est le formulaire qui crée un agenda dans le ⚙ de l’Agenda ▸ **Vos agendas**, pour les tâches seules : sa place, son nom, sa couleur, à qui elle est et à quoi elle sert. Sioul ne crée jamais de liste sur cet appareil de lui-même. Sans liste encore, la page montre le même formulaire à sa place.

Une liste créée ou supprimée sur son serveur, ou dans une autre application, apparaît ou s’en va pendant que Sioul tourne, sans le redémarrer : à chaque synchronisation, et dès que vous ouvrez Tâches ou l’Agenda (au plus une fois toutes les cinq minutes).

## Enregistrer un changement {#saving-a-change}

Le cercle devant une tâche la marque comme faite : son infobulle et les lecteurs d’écran disent **Marquer comme faite**, et un ✓ léger s’y montre quand vous le survolez. La fenêtre n’attend jamais l’écriture. La ligne montre la tâche faite tout de suite, et dit **Enregistrement…** jusqu’à ce qu’elle soit écrite ici, puis envoyée à son serveur. Un second clic entre-temps n’envoie rien : deux ordres contraires n’arrivent jamais au serveur. Une fois écrit, la ligne le garde jusqu’à ce que les vues l’aient lu : rien ne revient en arrière un instant. Quand un changement ne peut pas s’écrire, la ligne et la fiche de la tâche disent pourquoi, calmement, avec **Réessayer** et **Laisser** ; les changements suivants de la tâche attendent derrière lui, et rien ne s’écrit par-dessus. Une nouvelle tâche dont la liste a disparu entre-temps (supprimée sur son serveur ou dans une autre application) n’est jamais mise dans une autre liste : **Revenir au formulaire** rouvre son formulaire pour en choisir une. Un changement qui attend encore quand Sioul se ferme s’écrit au démarrage suivant. Il en va de même de chaque champ du formulaire d’une tâche, la date demandée comprise : chaque changement s’écrit à son tour, à part de la fenêtre, et une date demandée qui viendrait avant le début est dite tout de suite, rien n’étant écrit.

## Une étape en une ligne {#making-a-task-in-one-line}

Dans le formulaire d’une tâche, la ligne sous ses étapes (« Une étape, en une ligne ») prend une étape en une phrase ; elle va dans la liste de la tâche, avec son projet :

```
Appeler les impôts demain ~15m {30/10}
```

En fin de ligne, en français ou en anglais :

| Écrivez | Pour |
|---|---|
| demain, vendredi, semaine prochaine, dans 3 jours, 30/10, 30 octobre (ou en anglais : *tomorrow*, *friday*, *in 3 days*…) | le jour où elle peut commencer |
| `~15m` | le temps qu’elle prend |
| `#impôts` | un projet ou une étiquette |
| `{30/10}` | la date demandée, de l’extérieur : une échéance |
| `@appel`, `@écrire`, `@enligne`, `@dehors`, `@lire`, `@réfléchir`, `@faire` | son type |

Ce que Sioul a compris s’affiche en petites pastilles avant que vous appuyiez sur Entrée. Un premier mot qui le dit clairement donne aussi le type : « Appeler… » est un appel. « Demander… » ne dit rien, car ce peut être un appel ou un message.

Une tâche à part entière se crée dans son formulaire, jamais en une ligne : une ligne laisserait sa liste et ce à quoi elle sert non dits.

## Rien n’est en retard {#nothing-is-overdue}

- Un jour de début passé ne dit rien : la tâche est simplement libre.
- Une date demandée de l’extérieur se dit en temps restant : « Pour le 30 octobre : encore trois semaines ». Une fois passée : « Date demandée : le 2 octobre ». Jamais en rouge, jamais comptée.
- Le plan part toujours d’aujourd’hui. Un nouveau jour commence sans retard accumulé.

**Pas maintenant** est respecté sans discussion. Il remet l’étape à demain, avec les étapes qui y sont liées (celles qui l’attendent, ou qui font partie de la même tâche), pour que l’étape suivante vienne d’autre chose.

Rien ne compte ce que vous n’avez pas fait : ni série, ni score, ni nombre de reports. **Faites cette semaine**, replié sous Maintenant, montre ce qui a été fait.

## Comment est aujourd’hui ? {#how-is-today}

En haut de la page : **Clair**, **Brume** ou **Brouillard**. Il n’y a que vous pour le savoir ; rien n’est deviné d’après ce que vous faites.

- **Brume** garde moins pour aujourd’hui.
- **Brouillard** ne montre que les petites étapes. Une étape fait une journée complète.

La brume et le brouillard abaissent ce que tient la journée autant que sa place ([Ce que tient une journée](#what-a-day-holds)). Dire comment est aujourd’hui ne peut que rendre la journée plus légère, jamais plus pleine.

Une tâche peut aussi dire **ce que ça coûte**, dans son panneau : *léger*, *comme d’habitude*, *lourd*, ou *ça recharge* (une marche, de la musique). Un jour clair prend deux tâches lourdes, un jour de brume une seule, un jour de brouillard aucune. Ce qui recharge ne prend pas de place dans le plan et n’est jamais imposé : après une étape lourde, cela vous est proposé. Dès qu’un de ses coûts est noté ([plus bas](#what-it-costs-and-what-it-gives-back)), le mot suit les notes au lieu d’être choisi.

## Commencer, et s’arrêter {#starting-and-stopping}

Commencer est le plus difficile, alors Sioul y aide. **Commencer** propose d’abord **Juste deux minutes**, puis 15, 25 ou 45 minutes, ou **Sans fin fixée**. Il est dans Maintenant, sur la carte d’une tâche, et dans le menu d’une tâche (un clic droit ou un appui long) dans **Liste**, **Tableau** et **Gantt**, pour n’importe quelle tâche, à toute heure. Une tâche qui a des étapes se commence par ses étapes, une à une.

La fenêtre de concentration reste au premier plan pendant que vous travaillez ailleurs (sur un téléphone, elle flotte par-dessus la page, dans son coin en bas à droite, et s’efface le temps d’écrire un message). Un disque se vide, d’une couleur neutre, sans tic-tac et sans son. Sous Linux et sur Android, une notification montre aussi le temps qui court, avec **Pause** et **Arrêter** ([Temps](time.md#where-time-comes-from)).

- Pendant qu’elle tourne : **Pause** (**Reprendre** une fois en pause), **Cinq minutes de plus** quand la séance a une fin, et **Arrêter**.
- Deux minutes avant la fin : « Encore deux minutes : le moment de trouver où s’arrêter. »
- À la fin : **Continuer**, ou **S’arrêter ici, cela compte**.
- S’arrêter propose une ligne, **La prochaine fois, commencer par…**, montrée quand la tâche revient.
- **Indisponible pendant que j’y travaille**, sur le panneau de la tâche : tant que son minuteur tourne vous êtes indisponible, et avec **Pendant une indisponibilité** coché « Ne pas déranger » tient sur tous vos appareils ; son temps compte dans la disponibilité que vous partagez ([Indisponible](notifications.md#busy)). Désactivé sauf si vous le mettez. Sur une tâche avec des étapes, le minuteur d’une étape vous rend indisponible aussi. Sous l’interrupteur, une ligne dit ce que la disponibilité que vous partagez contient pour la tâche, ou que son temps n’est pas encore connu.

Le temps est noté pour la tâche, et pour son projet : pour le facturer, et pour apprendre combien de temps les choses prennent vraiment ([Temps](time.md)). Le temps passé sur les étapes d’une tâche compte aussi pour la tâche : une fois qu’elle est faite, il est tout entier comparé à la première estimation de la tâche ([Comment le plan apprend](time.md#how-the-plan-learns-from-your-time)). Un minuteur oublié est coupé quand vous l’arrêtez, et le moment le dit ([Temps](time.md#where-time-comes-from)). Toutes les 45 minutes, sauf si vous le changez dans [Santé](health.md#moving), une pause pour bouger est proposée : **Faire la pause**, avec une ligne sur où vous en êtes, ou **Pas maintenant** ; manquée, la séance continue de compter.

**Où vous en étiez.** Chaque fois que quelque chose vous interrompt (une pause, un repas, la nuit, la fin de la journée, un minuteur arrêté), vous pouvez laisser une ligne sur où vous en étiez ; **Nouveau ▾ ▸ Où j’en suis…** en laisse une à tout moment. Elle revient en haut du Porche et de la page Tâches, et dans la fenêtre de concentration, jusqu’à ce que vous appuyiez sur **C’est fait**. Quand vous [partagez entre vos appareils](sharing.md), vos autres appareils la montrent aussi.

### Qu’est-ce qui rend cela difficile ? {#what-makes-it-hard}

Cinq réponses : *Je ne sais pas par où commencer*, *C’est trop gros*, *Cela me pèse*, *C’est ennuyeux*, *Pas d’énergie aujourd’hui*. Chacune apporte une aide : les détails de la tâche ouverts, avec ses notes et ses courriels ; une étape ajoutée ; deux minutes proposées (**Juste deux minutes**, sous la carte : le temps ne démarre que si vous appuyez) ; ou une journée plus légère. Seul **Commencer** fait démarrer le temps.

## La journée {#the-day}

**La journée** est le Jour de l’[Agenda](agenda.md#day-and-week), dans son propre onglet ici, sur aujourd’hui : tout ce qui a une heure s’y affiche, et ses cartes, ses glissements et son « + » marchent comme dans l’Agenda ; ◂ et ▸ mènent aux jours autour, **Aujourd’hui** y ramène. **Maintenant** y mène aussi (« Toute la journée »). Elle dispose aujourd’hui heure par heure : vos heures selon ce à quoi elles servent (travail, vos démarches, loisirs), les événements à leur heure, vos repas et vos siestes ([Santé](health.md#meals-rest-and-sleep)), et les étapes que le plan donne aujourd’hui dans les heures prévues pour elles, à partir de maintenant, avec une pause entre elles. Elle montre les étapes de chaque domaine, quelle que soit l’heure ; le bouton à côté d’**Agendas** (« Tous les domaines ▾ ») garde celles des domaines que vous cochez ([Quelles étapes](agenda.md#day-and-week)). Le temps gardé avant et après une tâche ou un événement s’affiche à part, « Autour : … ». Une ligne montre l’heure qu’il est ; l’étape en cours est mise en évidence, la suivante entourée d’un trait. Ce que vous avez fini aujourd’hui reste là où cela s’est terminé, coché ✓ et estompé.

La journée suit l’horloge : la ligne avance avec les minutes, et la journée est disposée à nouveau à partir de maintenant toutes les cinq minutes et chaque fois que vous revenez dans Sioul, avec ce que vos autres appareils ont marqué ou noté entre-temps, et aussitôt que quelque chose change ce qu’elle tient ([Le plan](#the-plan)).

C’est une disposition à regarder, jamais un emploi du temps : rien n’est écrit dans les tâches ; une heure à laquelle vous fixez une étape est un événement de votre agenda ([plus bas](#pinned-to-a-time)). Ce qui ne tient pas avant la fin de la journée garde sa place dans le plan, et une ligne le dit.

**Déplacer une étape à la main** : faites-la glisser vers une autre heure d’aujourd’hui. Elle y est fixée ([plus bas](#pinned-to-a-time)) : son créneau va dans votre agenda, aussi long que l’étape que vous avez fait glisser, et la journée dispose les autres étapes autour. Son heure s’affiche en couleur. Clic droit (ou gardez le doigt dessus puis lâchez) pour **Laisser le plan la placer**, qui retire le créneau. Rien d’autre de la tâche ne change : son jour de début et sa date demandée restent tels que vous les avez réglés. Vous pouvez aussi faire glisser un repas ou une sieste (comme sur la page [Santé](health.md#the-day-and-the-week)) et un événement d’un agenda où vous pouvez écrire (comme dans l’[Agenda](agenda.md#moving-an-event-by-hand)). Pendant que vous faites glisser, les nouvelles heures s’affichent, de cinq en cinq minutes ; lâchez, et **Annuler** attend dix secondes. À la souris, appuyez et faites glisser ; sur un écran tactile, gardez le doigt jusqu’à ce que le bloc se soulève, puis faites-le glisser ; un simple balayage fait défiler.

La journée répartit ce qu’elle demande :

- jamais deux étapes lourdes d’affilée ;
- après une étape lourde, une légère, ou d’abord un quart d’heure de pause ;
- deux étapes qui pèsent sur la même chose (réflexion, émotions, anxiété, le corps) sont séparées quand une autre peut venir entre elles.

Elle garde deux moments de **Du temps pour vous**, d’une demi-heure chacun :

- l’un juste après l’étape ou le rendez-vous le plus lourd de la journée ;
- l’autre le soir, une fois vos heures finies.

Ils sont à vous, à remplir ou à laisser vides, et calmes : les messages des sites et les pauses pour bouger attendent qu’ils finissent. Les prises, les repas, les codes demandés, les appels et l’alarme d’un événement passent toujours. Une fois que vous avez dit que certaines choses vous rechargeaient bien ([Comment ça s’est passé ?](#how-was-it)), l’une d’elles peut être proposée, une autre chaque jour. **Du temps pour vous** se désactive dans le ⚙ des tâches.

Après la dernière étape, un peu de temps est **Gardé libre, si des étapes prennent plus longtemps** ([Combien de temps prennent les choses](time.md#how-long-things-take)). Quand quelque chose a changé ce que tient aujourd’hui, une ligne au-dessus de la journée dit pourquoi, en mots.

<figure markdown="span">
  [![La journée : Aujourd’hui, ◂ et ▸ à côté de sa date, puis Agendas, Tous les domaines et Afficher ; une phrase sur ce qui vient ensuite, et une question de l’agenda de Léa, « Qui s’en charge ? », avec Moi, Sam et Plus tard. En dessous, une colonne d’heures sous une légende pour le travail et vos démarches : les repas, une tâche faite ce matin, un événement, une ligne à l’heure actuelle, les étapes de l’après-midi à leurs horaires à côté d’un créneau de Sam, puis « Gardé libre, si des étapes prennent plus longtemps », « Du temps pour vous » et la répétition de la chorale du soir.](../assets/screens/fr/tasks-day.png){ loading=lazy }](../assets/screens/fr/tasks-day.png "Ouvrir l’image en grand")
  <figcaption>La journée : les événements, et les étapes qui trouvent place autour.</figcaption>
</figure>

## Liste, Tableau, Gantt {#list-board-timeline}

À un onglet de Maintenant :

- **Liste** : chaque tâche ouverte dans l’ordre du plan, groupées **Par projet** ou **Par liste**, avec une recherche, et **Faites aussi** sur demande. **Avec une date demandée** ne liste que les tâches qui en ont une, la plus proche d’abord, chacune sur sa ligne. Les tâches facultatives viennent en dernier. Une tâche qui a des étapes tient sur une ligne : « Aller chez le médecin · jeu. 29 oct. 14:00 · prochaine étape : Se brosser les dents » (l’heure de son rendez-vous, quand elle en prépare un, puis son étape suivante) ; sa flèche ▸ montre ses étapes dessous, dans leur ordre, et ▾ les replie. Sioul se souvient de celles que vous avez ouvertes ; une recherche montre chaque étape.
- **Tableau** : *Libres de commencer*, *Commencées*, *En attente*, *Faites* (les deux dernières semaines). Une tâche qui a des étapes tient sur une carte, là où en est son étape la plus avancée, jusqu’à ce que sa flèche montre ses étapes. Les cartes se déplacent par glisser-déposer, à la souris ou au pavé tactile ; sur un écran tactile, glisser fait défiler le tableau. Sur un téléphone, les colonnes se suivent l’une sous l’autre. « En attente » est décidé par ce que chaque tâche attend, et chaque carte dit quoi. Au-delà de trois tâches commencées, une ligne demande : « En finir ou en garer une ? »
- **Gantt** (elle s’appelait Calendrier) : chaque tâche ouverte sur ses jours, la date demandée en petit losange, les jours sans place grisés. Une tâche qui a des étapes tient sur une barre, sur les jours de ses étapes, jusqu’à ce que sa flèche les montre. Un projet, ou tous. Le bouton **Gantt** d’un projet ouvre cette vue, limitée au projet.

<figure markdown="span">
  [![La Liste : un champ de recherche, « Par projet », « Faites aussi » et Sélectionner en haut ; les tâches groupées par projet, une tâche plus grande repliée sur une ligne avec sa prochaine étape dessous, les autres chacune avec la date demandée en jours restants, à peu près le temps qu’elle prend et ce qu’elle attend ; puis les tâches sans projet.](../assets/screens/fr/tasks-list.png){ loading=lazy }](../assets/screens/fr/tasks-list.png "Ouvrir l’image en grand")
  <figcaption>La liste, par projet.</figcaption>
</figure>

Trois choix sous les onglets, **Tous les projets**, **Tous les types** et **Toutes les catégories**, ne montrent que les tâches d’un projet, d’un type ou d’une catégorie, dans chaque vue, Maintenant compris : « le prochain appel ». Quand des tâches sont assignées à des personnes, un quatrième, **Tout le monde**, ne montre que les tâches d’une personne. Chercher a les siens, qui partent des trois premiers. Le plan reste entier : un appel qui attend un message attend toujours. Sioul se souvient de vos choix. Sur un téléphone, ils se replient derrière un seul bouton, **Filtres**, qui dit combien sont choisis : « Filtres (2) ».

**Vos heures ne façonnent que Maintenant.** La journée, Liste, Tableau, Gantt et Chercher montrent chaque tâche, travail, administratif et loisirs, quelle que soit l’heure : une tâche de travail y est aussi le soir, et La journée montre les étapes du jour de toutes. Maintenant reste calme et montre ce à quoi l’heure sert.

**Agendas**, à côté, est le filtre de l’agenda lui-même, ses listes de tâches ici ([Agenda](agenda.md#several-agendas)). Sur Maintenant, une liste qu’il laisse de côté, une liste de travail le soir ou une que vous avez décochée, garde ses tâches hors de la vue, le plan entier. Sur Liste, Tableau, Gantt et Chercher, seul ce que vous avez dit laisse une liste de côté, comme sur La journée, La semaine et Le mois de l’Agenda : une que vous y avez décochée ou que vous gardez cachée, ou toute liste hors d’un ensemble que vous avez choisi ; jamais les heures. Ce que vous cochez tient jusqu’à ce que vos heures de travail changent. Une liste que vous lisez seulement reste telle quelle : ses tâches s’ouvrent pour être lues.

## Chercher, et changer plusieurs à la fois {#search}

**Chercher**, le dernier onglet en haut de la page Tâches et de l’Agenda, trouve les tâches dans la page Tâches et les événements dans l’Agenda, quelle que soit l’heure. Il se présente de la même façon dans les deux pages, dans cet ordre :

- des **mots** du titre, des notes ou du lieu, chaque mot quelque part, sans tenir compte des accents ni des majuscules ;
- **Tous les projets**, **Sans projet** ou l’un d’eux ; de même pour le **type** et la **catégorie**. Un événement n’a pas de type : **Sans type** garde chaque événement, un type aucun ;
- **Toutes les dates**, ou **Entre deux jours**, l’un des deux laissé vide pour ne pas borner. Une tâche y tombe par sa date demandée, son jour pour commencer ou le jour où elle a été faite ; un événement par son heure, un événement qui se répète par ses fois entre les deux ;
- pour les événements : **Avec des invités** ou **Sans invités** (vous-même ne comptez pas parmi les invités), et **Confirmé**, **À confirmer**, **Annulé**, autant que vous en cochez ;
- pour les tâches : **Faites** ou **Pas faites**, **Avec une date demandée** ou **Sans date demandée**.

Ce qui vient est listé d’abord, le plus proche d’abord, puis le passé, le plus récent d’abord, puis ce qui n’a pas de date. Un appui ouvre sa fiche.

Dans la page Tâches, Chercher a son propre projet, son type et sa catégorie : les trois choix sous les onglets, et la ligne qui ajoute une tâche, n’y sont pas affichés. Chercher part du projet, du type et de la catégorie choisis dans les autres onglets, affichés comme choisis ; ce que vous changez dans Chercher reste dans Chercher, et les autres onglets gardent les leurs. Sur un téléphone, les choix se replient derrière un seul bouton à côté des mots, **Filtres**, qui dit combien sont choisis (« Filtres (2) ») ; ils s’affichent d’emblée quand l’un d’eux est choisi.

**Agendas** reste à sa place : Chercher ne trouve que ce qui est dans les agendas qu’il montre, une tâche par sa liste, un événement par son agenda. Quand il laisse de côté ce que la recherche aurait trouvé, une ligne sous les résultats le dit (« Deux résultats dans des agendas non cochés. »), et **Les afficher tous** les montre tant que vous restez sur Chercher ; **Revenir aux agendas cochés** y revient.

**Changer plusieurs à la fois**, dans la liste des tâches et dans Chercher : **Sélectionner**, à côté du champ de recherche, met une case sur chaque ligne et la barre au-dessus de la liste tout de suite ; un clic ou un appui sur une ligne la choisit ou la laisse alors, et **Sélectionner** de nouveau, ou **×** sur la barre, laisse tout. En raccourci, **Ctrl** avec un clic choisit une ligne, **Maj** avec un clic chaque ligne depuis la dernière choisie, et sur un écran tactile un appui long choisit ; chacun allume **Sélectionner**. La barre les change tous d’un seul geste : **Projet**, **Type**, **Catégorie**, **Jour…** (la date demandée d’une tâche, son heure gardée ; un événement déplacé à ce jour, à son heure), **État**, **Liste ou agenda**, **Faites**, **Supprimer**. **Annuler** sur la ligne d’état remet tout comme avant ; une suppression attend dix secondes, comme une seule. Ce qu’un changement groupé laisse tel quel est dit sous la barre, chacun avec pourquoi : une réunion avec d’autres (changez-la depuis sa fiche, qui prévient ses invités), un agenda ou une liste que vous lisez seulement, un événement qui se répète déplacé à un autre jour (depuis sa fiche), une liste qui ne garderait pas tout d’une tâche.

## Une tâche, ouverte {#a-task-open}

Une tâche s’ouvre dans sa carte à droite, à côté de la liste (sur un petit écran, elle prend la page), depuis n’importe quelle vue et depuis l’[agenda](agenda.md) : un clic dessus, **Détails** dans son menu (clic droit, ou appui long sur un écran tactile), ou **Détails** sur la carte de Maintenant. Rien ne démarre sans vous.

**La largeur de la fiche est à vous**, sur un ordinateur : faites glisser son bord gauche, là où une courte poignée s’affiche. Au clavier, appuyez sur Tab jusqu’à ce que le bord soit entouré, puis ← élargit la fiche et → la rétrécit, quatre fois plus avec Maj ; aucune touche de lettre n’y fait rien. Un double appui sur le bord, ou Entrée, redonne à la fiche sa propre largeur. La largeur est gardée sur cet appareil, une pour chaque taille de fenêtre, entre la largeur d’un téléphone et une bande de la page gardée en vue. Chaque fiche s’ouvre à cette largeur, celle d’une tâche comme celle d’un rendez-vous, depuis Tâches, l’Agenda, Projets, Chercher ou les liens d’un message. Si large que soit la fiche, ses notes gardent une ligne d’environ 75 caractères, qui se lit bien. Sur un téléphone, la fiche prend toute la page, comme avant.

- **Commencer**, **Fait**, **Pas maintenant**, **Faire à…** ([fixée à une heure](#pinned-to-a-time)) et **Abandonner** (plus à faire finalement : gardée, barrée, hors du plan ; **Rouvrir** la ramène), puis ce qui compte, en mots : sa date, sa durée, ce qu’elle attend, où vous en étiez, le temps passé ; et, quand il y a quelque chose à dire, **Combien de temps ça prend, d’habitude**, comparé à vos premières estimations. Une tâche qui a des étapes n’a aucun de ces cinq boutons : ses étapes se commencent et se font une à une. Dessous, **Indisponible pendant que j’y travaille** ([plus haut](#starting-and-stopping)) ;
- en haut, le rendez-vous qu’elle prépare, avec dessous l’heure de partir (« Partir à 13:10 · Bus 24 ») ;
- ses étiquettes, à qui elle est **Assignée** (chaque nom se sélectionne et se copie, ou se copie depuis son menu : le nom, l’adresse, ou les deux), **ses étapes** dans leur ordre (chacune se coche ici ; leurs minutes s’additionnent), puis ses notes avec leur liste à cocher, **ce qu’elle attend**, chaque attente avec son délai quand elle en a un (« deux semaines après elle »), et ce qu’elle libère ;
- ses champs en mots, ceux qui sont dits : **Peut commencer le**, **Avant** et **Après**, ce qu’elle demande et ce qu’elle apporte, **Ce que ça coûte**, **Projet**, **Facturé**, **Type**, **Pour**, **Demande un bureau ouvert**, **Revient**, **Liste** ; ses notes, leur Markdown dessiné sans risque (pas de HTML, pas d’image, des liens ouverts par votre navigateur ; une liste de lignes `- [ ]` montre ses cases) ;
- **Lié à cela** : le courriel d’où elle vient, ses notes, les personnes, les brouillons, le projet. En bas, **Ajouter ▾** crée quelque chose de nouveau lié à elle, de chaque type que vous faites dans Sioul : **Un événement** aussi long que son estimation, **Une note**, **Un courriel**, qui commence un brouillon aux personnes qu’elle concerne, **Du temps passé sur cette tâche**, un papier, un paiement… ([Faire quelque chose de nouveau à partir d’une chose](ties.md#add)) ; **Lier à…** y lie tout le reste ; **Liens** montre toute la chaîne, ce à quoi ces choses sont liées aussi ([Les liens](ties.md)). **Supprimer** termine la rangée ; le **✕** en haut à droite de la fiche la ferme.

**Modifier**, en haut, change les détails en son formulaire, et **Détails** revient aux détails. Chaque champ est gardé au fur et à mesure :

- **ses étiquettes**, chacune avec × pour l’enlever, et une de plus, tapée ou choisie parmi celles en usage (« + étiquette ») ;
- **Assigné à** : les personnes qui la font, sur une liste que vous partagez avec elles. Chacune a × pour la retirer ; « + quelqu’un » en ajoute une, par son nom ou son adresse, complétée depuis vos contacts. Sa fiche de contact reste liée à la tâche, et personne ne reçoit d’invitation ;
- **ses étapes**, et une de plus en une ligne (« Une étape, en une ligne »), qui vient après les autres. Leur ordre est le vôtre : chaque étape a une poignée ⠿ ; faites glisser une étape avec une souris à une autre place, ou passez par son menu (clic droit, ou appui long sur un écran tactile), **Monter** et **Descendre** ; au clavier, Alt+↑ et Alt+↓. Le même menu propose **Découper cette étape** (l’étape ouverte, pour lui donner des étapes à elle), **En faire une tâche à part**, et **La ranger dans la liste**, qui fait de l’étape un élément de la liste à cocher de la tâche (une étape qui tient plus que des mots et une coche, une durée ou une attente par exemple, dit d’abord ce qu’elle perdrait) ; **une étape de…** : la tâche dont elle fait partie, trouvée par son titre (« Une étape de… (le titre d’une tâche) ») ; elle va dans la liste de cette tâche avec ses propres étapes, après les étapes qui y sont. Une étape montre plutôt « Une étape de … », avec × pour en refaire une tâche à part. Le menu d’une tâche dans les listes propose aussi **En faire une étape de…**, et, pour une étape, **En faire une tâche à part**. Chaque changement le dit dans la ligne d’état, avec **Annuler** ; **ce qu’elle attend** (« Attend… » : une autre tâche, trouvée par son titre), et, pour la prochaine attente ajoutée, **Puis attendre** : un délai en jours, en semaines ou en mois une fois l’autre faite (« la réponse arrive sous deux semaines », « deux mois de silence valent refus » ; 0, aucun), les mois comptés sur le calendrier (depuis le 31 décembre, deux mois finissent le dernier jour de février) ;
- sous **Plus** : **Peut commencer le**, **Date demandée** avec son heure ([Une date demandée et son heure](#a-date-asked-and-its-hour)), **Prend environ**, **Avant** et **Après** (le temps de se préparer, d’y aller et d’en revenir : gardé libre autour d’elle dans votre plan, jamais compté comme une pause ; la journée ne coupe jamais une telle tâche en morceaux), ce qu’elle demande et ce qu’elle apporte, **Projet**, **Facturé** ([Temps](time.md)), **Ce que ça coûte**, **Type**, **Demande un bureau ouvert** (et les horaires de ce bureau, quand ce ne sont pas les horaires habituels), **Revient** (la répétition), et **Notes, en Markdown**, avec **Ajouter une liste à cocher** dessous. Sa **Liste** et ce à quoi elle sert, **Pour** (travail, vos démarches, loisirs : voir [Heures](hours.md)), se tiennent en haut du formulaire, au-dessus de son titre. Choisir une autre **Liste** y déplace la tâche ; quand cette liste ne garderait pas tout (Google Tasks garde moins), Sioul dit quoi, et demande d’abord.

Tout peut devenir une tâche : un courriel, une ligne d’une note, un événement à préparer.

## La fin de la journée {#the-end-of-the-day}

**Travail fini pour aujourd’hui**, en bas de Maintenant, termine la journée de travail, tôt ou non. Il ouvre d’abord une courte feuille :

- ce que vous avez dit du matin, et ce que le plan en a fait : « Ce matin : brume. Le plan a gardé une journée plus légère. » ;
- **La journée a été :** légère, habituelle, lourde ou ressourçante ;
- **Le mélange :** trop plein, juste ce qu’il faut ou trop vide ;
- une note si vous voulez, en Markdown, avec **Aperçu** ;
- vos notes des derniers jours, repliées, avec les mots que vous aviez alors.

Chaque réponse est facultative. **Travail fini pour aujourd’hui** la clôt sans réponse comme avec ; **Pas maintenant** ne change rien. Rien ne demande s’il faut s’arrêter, et rien ne compare ce qui était prévu à ce qui a été fait. « Annuler » attend dans la ligne d’état.

Puis un écran court, lu en dix secondes, dit :

- quand le travail revient, et que le reste de la journée est à vous ;
- ce qui a été fait ou avancé, s’il y en a ;
- que tout le reste a sa place ;
- la première étape au retour du travail, que vous pouvez dire à votre façon (« Après le petit-déjeuner, ouvrir le formulaire ») ;
- une date demandée d’ici là, s’il y en a une, avec **Demander un délai**, qui écrit un brouillon aux personnes que la tâche concerne, à relire et à envoyer vous-même (rien ne part tout seul), ou que vous laissez ;
- et ce qui passe encore : les codes à usage unique, et les messages des proches que vous avez choisis.

Ce qui n’a pas été fait n’est pas compté. Le jour travaillé suivant s’ouvre sur cette première étape. D’ici là, le travail se repose ([le calme](hours.md#quiet-time)).

**À la fin de vos heures**, la ligne d’état propose **Travail fini pour aujourd’hui**, et une notification discrète dit « Les heures de travail sont finies », une fois, jamais pendant le sommeil ni pendant une réunion. Sous Linux et sur Android, la notification a aussi **Travail fini pour aujourd’hui** ; sur un Mac et sous Windows elle n’a pas de bouton, et un clic dessus fait venir Sioul (sous Windows, ouvre la même feuille). Pressée une fois la journée tournée (5 h), elle n’ouvre rien. Sur Android, elle ne vient à l’heure qu’avec « Alarmes et rappels » autorisé (Paramètres ▸ Appareils, la carte de ce téléphone, ou Cette tablette) ; sans cela, le plus souvent elle ne vient pas. Une journée finie sans le bouton se clôt comme d’habitude ; sa revue reste proposée jusqu’au soir.

**À toute heure**, deux boutons en bas des lieux closent la journée de travail, **Travail fini pour aujourd’hui** (une liste cochée), et toute la journée, **Journée finie, avant de dormir** (une lune), l’un sous l’autre. La ligne d’état ne propose chacun qu’à son heure ; ces boutons sont toujours là, sur un petit écran dans le tiroir des lieux. Sur un ordinateur, le menu de l’icône de Sioul dans la zone de notification (sur un Mac, dans la barre des menus) a les deux mêmes.

**Avant de dormir**, **Journée finie, avant de dormir** revient sur toute la journée : travail, démarches et loisirs ([Santé](health.md#before-sleep)).

Vos réponses restent sur vos appareils, dans des fichiers lisibles, et voyagent scellées avec la partie **Temps** du partage. Le mélange est ce dont le plan apprend : quelles journées se sont bien passées, lesquelles ont été trop pleines. Rien n’est montré comme un score.

## Où vivent les tâches {#where-tasks-live}

Les tâches sont des tâches standard, dans des listes de tâches sur votre serveur d’agenda : votre téléphone et vos autres programmes les voient. Sioul écrit ce qui les relie (étapes, attentes, liens, types) dans les termes de la norme elle-même, pour qu’un programme qui garde ce dont il ne se sert pas le garde aussi. Une tâche fixée à une heure a son créneau dans un agenda, comme un événement ordinaire, lié à la tâche dans les deux sens.

Peu d’autres applications de tâches comprennent les attentes entre tâches. La plupart montrent une attente comme une étape de l’autre tâche, et certaines, quand vous y changez une telle tâche, changent l’attente en étape pour de bon, ou la perdent. Quelles applications gardent quoi : [Fonctionne avec](compatibility.md#other-apps-on-the-same-accounts).

Google Tasks garde moins : une liste là-bas grise ce que Google ne garde pas (un jour de début, une durée, un projet, un type, l’attente d’une autre tâche…), en disant pourquoi. Une liste peut aussi vivre seulement sur cet appareil.

## Pendant le calme, et pendant le sommeil {#in-quiet-time-and-while-you-sleep}

Pendant le calme ([Les heures](hours.md#quiet-time)), **Maintenant** ne garde que ce qui convient au moment présent : pendant les loisirs et un repas, ce qui est à vous ; le travail attend son retour. Les autres onglets montrent tout, quelle que soit l’heure. Une tâche que vous créez sur la page Tâches reste en vue dans Maintenant jusqu’à ce que vous quittiez la page, quelles que soient les heures, et sa ligne dit quand elle revient : « Hors de ces heures : de retour demain à 09:00. »

Pendant le sommeil ([Les heures](hours.md#sleep) : la nuit, du moment de se détendre au réveil ; une sieste), **Maintenant** attend derrière une phrase, « Sommeil : rien ne dérange jusqu’à 07:00. », et **Montrer quand même**. Les onglets restent à portée : **La journée**, **Liste**, **Tableau**, **Gantt** et **Chercher** montrent tout. Dans Maintenant, **Nouveau ▾ ▸ Une tâche** le montre quand même, le formulaire d’une nouvelle tâche ouvert. Les rappels des tâches attendent aussi, jusqu’au réveil.

## Pour aller plus loin {#going-further}

### Fixée à une heure {#pinned-to-a-time}

**Faire à…**, dans les détails d’une tâche, la fixe à un jour et une heure : son créneau, un événement à part entière, va dans un agenda du compte de la tâche, jamais d’un autre compte : l’agenda que nomme le ⚙ des tâches, s’il est de ce compte ; sinon « Tâches planifiées » à côté de la liste de la tâche, si vous en avez un d’avant ; sinon l’agenda où vont les nouveaux événements, s’il est de ce compte aussi (pour une liste gardée sur cet appareil seulement, un agenda de cet appareil). Sans agenda, le moment reste sur la tâche même, et Sioul dit où en choisir un. Sioul ne crée jamais d’agenda de lui-même, sur un serveur ou sur cet appareil, puisque votre compte peut ne pas avoir le droit d’en créer : pour donner aux créneaux un agenda à eux, créez-le dans Agenda ⚙ sous le nom que vous choisissez, puis choisissez-le dans le ⚙ des tâches. Il dure ce que le plan donne à la tâche, sauf si vous en décidez autrement. Il s’affiche dans tout agenda, celui de votre téléphone aussi, et la tâche et son créneau sont liés dans les deux sens. Ses détails montrent alors une épingle et quand, sous son titre : « Fixée : jeudi 8 octobre, 10:00–10:30 ». Un clic là ouvre le créneau dans l’agenda ; son menu (**⋮**, un clic droit, un appui long sur un écran tactile) propose **Déplacer…** et **Laisser le plan la placer**. Dans la liste et sur le tableau, sa ligne montre une petite épingle et son heure ; Maintenant montre l’épingle quand l’étape suivante est fixée, et la journée en marque son étape.

- **Le plan place la tâche dans son créneau**, quoi qu’il y ait là, et autour ce qui tient encore. Le créneau compte une fois, comme la tâche : jamais comme un événement en plus.
- **Déplacez-le** avec **Déplacer…**, en faisant glisser l’étape dans [la journée](#the-day), ou en faisant glisser le créneau dans l’[agenda](agenda.md#tasks-pinned-to-a-time) ou dans tout autre programme d’agenda : la tâche suit, à la synchronisation suivante pour un autre programme. Supprimez le créneau n’importe où, et le plan replace la tâche.
- **Laisser le plan la placer** retire le créneau ; **Annuler** attend dix secondes.
- **Son jour et son heure** se règlent comme ceux d’un événement, au clavier seul ou au pointeur seul ([Un jour et une heure](agenda.md#a-day-and-an-hour)).
- **Le créneau passe et la tâche n’est pas faite** : le plan la replace. Le créneau reste dans votre agenda tel qu’il était ; rien n’est dit, rien n’est compté.
- **Faite ou abandonnée** : un créneau encore à venir part, son temps libéré ; un créneau en cours finit à ce moment-là ; un créneau passé reste, la trace du moment où le travail a été fait. Une tâche supprimée emporte ses créneaux à venir, et **Annuler** ramène les deux.
- **Une tâche qui revient** : un créneau fixe un seul de ses tours ; le tour suivant est planifié comme d’habitude.
- **Pas d’alarme dans le créneau**, sauf si vous en demandez une dans le ⚙ des tâches : Sioul vous le rappelle comme tout événement, et un téléphone vous le rappellerait deux fois.
- **Le créneau garde le titre de la tâche**, changé avec elle.
- **Vos repas** se décalent après un créneau comme après tout événement.

### Une liste à cocher {#a-list-to-tick}

Les notes d’une tâche, ou d’un événement, peuvent tenir une liste : ce qu’il faut emporter, ce qu’il faut vérifier. Écrivez-la dans les notes en lignes qui commencent par une case, `- [ ] Carte Vitale`, ou passez par **Ajouter une liste à cocher** sous les notes, dans le formulaire de la tâche comme dans celui de l’événement. Une ligne qui finit par deux-points juste avant les éléments nomme leur groupe (« À emporter : », « À vérifier : ») ; les lignes en retrait sous un élément en sont le détail.

- **Cochez-la là où vous la lisez** : dans les détails de la tâche, ou sous **Plus** pour un événement, un appui sur une case la coche, un autre la décoche. Son menu (clic droit, ou appui long sur un écran tactile) propose aussi **Pas besoin cette fois**, qui n’est ni fait ni manqué.
- **La case d’une tâche montre sa coche tout de suite**, dans sa fiche et dans **À emporter** d’un rendez-vous : la coche s’écrit en arrière-plan, à son tour avec les autres changements de la tâche, et la ligne d’état le dit avec **Annuler**. Seules les fiches qui montrent la tâche la relisent ; les listes, le plan et l’agenda restent tels quels, puisqu’une coche ne change aucun d’eux. Quand la coche ne peut pas s’écrire (la liste a changé entre-temps, une liste que vous lisez seulement), la case revient comme avant, et la fiche dit pourquoi, avec **Réessayer** et **Laisser**.
- **Rien ne la compte.** Un élément n’est pas une tâche : il n’est jamais planifié, jamais en retard, jamais demandé. Pour faire de quelque chose une étape à part, ajoutez une étape.
- **Les autres programmes montrent la liste telle qu’elle est écrite**, une ligne chacun, « - [ ] Carte Vitale » ; vous pouvez y cocher un élément en tapant un x entre les crochets.
- **Cochée sur deux appareils à la fois**, chaque coche est gardée : deux appareils qui cochent des éléments différents n’en perdent aucun.
- **Un élément peut devenir plus** : son menu propose **En faire une étape** (une étape de la tâche, après ses étapes, sa coche gardée) et **En faire une tâche** (une tâche à part, liée à la tâche ou à l’événement qui la tenait).
- **Seules vos propres listes se cochent** : les notes d’une invitation, ou une liste que vous pouvez seulement lire, montrent leurs cases telles qu’elles sont.
- **Dans une liste Google Tasks**, les notes tiennent 8 192 caractères au plus : Sioul le dit avant qu’elles ne soient coupées, et garde ce que vous avez tapé.

### Ce qu’elle demande, et ce qu’elle apporte {#what-it-costs-and-what-it-gives-back}

Quatre tuiles, dans le formulaire d’une tâche et dans celui d’un événement, deux par deux (l’une sous l’autre quand la place manque) : **Réflexion**, **Émotions**, **Inquiétude** et **Corps et sens**, puis **Ce que ça apporte** en dessous. Chacune prend un nombre de 0 à 10, comme vous le ressentez, et pose en petit une question sur ce qui compte :

| Tuile | Ce qu’elle demande |
|---|---|
| **Réflexion** | Décider, beaucoup de choses à garder en tête, quelque chose de nouveau à apprendre ? |
| **Émotions** | Parler à quelqu’un, le regard des autres, la peur de décevoir, un souvenir douloureux ? |
| **Inquiétude** | Une échéance, une réponse que vous attendez, le risque de vous tromper ? |
| **Corps et sens** | Bouger, rester debout, le bruit, la foule, les écrans, un trajet ? |
| **Ce que ça apporte** | Est-ce que ça vous apportera quelque chose : du repos, de la joie, du sens ? |

- **Un appui donne une valeur.** Chaque jauge a une petite case pour 0, puis dix cases pour 1 à 10 : touchez celle que vous voulez dire. Touchez-la encore et la tuile dit de nouveau **non noté**. 0 est une note, pas un blanc : il dit *rien*.
- **Au clavier**, Tab passe d’une tuile à l’autre ; un chiffre donne 0 à 9, **+** ou **=** donne 10, les flèches montent ou descendent d’un cran, et Suppr efface.
- **Un mot à côté de chaque nombre** dit ce qu’il vaut, comme sur l’échelle qui sert à noter l’effort dans le sport et dans la gestion de l’énergie : *rien*, *très léger*, *léger*, *modéré* (3 et 4), *lourd* (5 et 6), *très lourd* (7 à 9), *au maximum*. Ce que ça apporte va de *rien* à *pleinement*, en passant par *un peu*, *modérément*, *nettement* et *beaucoup*.
- **Ce que vous avez dit avant.** Si vous avez dit comment cette tâche s’est passée les dernières fois, ou des tâches de son type ([Comment ça s’est passé ?](#how-was-it)), les tuiles non notées montrent ces valeurs en pâle, et une ligne dit d’où elles viennent. **C’est bien ça** les prend toutes ; un appui sur une tuile ne règle que celle-là. Rien de pâle n’est gardé tant que vous ne l’avez pas choisi.
- Chaque valeur est gardée dès que vous la donnez. Dès qu’un coût est noté, **Ce que ça coûte** suit les notes, montré plutôt que choisi : *léger* quand aucun coût ne dépasse 3, *comme d’habitude* jusqu’à 6, *lourd* à partir de 7 ; *ça recharge* quand l’apport est de 5 ou plus et qu’aucun coût ne dépasse 3. C’est ainsi que le plan compte les tâches lourdes qu’un jour peut tenir ([Comment est aujourd’hui ?](#how-is-today)).

Les émotions comptent quand il faut les cacher ou les porter, pas seulement quand elles sont tristes ; l’inquiétude compte l’appréhension avant et après, pas seulement pendant ; le corps et les sens comptent la station debout, le bruit, la lumière et la foule. Les questions demandent ce qui remue les émotions plutôt que de quelle émotion il s’agit, pour qui a du mal à les nommer ([ce que dit la recherche, en anglais](https://sioul.aurelienpierre.com/dev/research.html)).

### Comment ça s’est passé ? {#how-was-it}

Quand une tâche est faite, la ligne d’état propose **Comment ça s’est passé ?** un moment ; les détails d’une tâche faite le proposent aussi. Cela ouvre les mêmes tuiles, une fine marque sur chaque jauge là où vous l’aviez prévu. Seul ce que vous touchez est gardé, comme ressenti, à côté de ce que vous aviez prévu ; le reste demeure non noté, jamais recopié de la prévision, et rien de pâle n’y est proposé. Ignorez-le et rien ne change : ce n’est jamais redemandé, jamais compté.

### Les bureaux ont des horaires {#offices-have-hours}

Une tâche marquée **Demande un bureau ouvert** n’est proposée que pendant l’ouverture de son bureau, et n’est prévue que ses jours-là, jamais un jour férié que Sioul connaît. Un samedi, l’étape suivante est une étape que vous pouvez faire. Les horaires de son bureau sont, du plus précis au plus général : ceux saisis sur la tâche, avec une pause de midi ; sinon ceux de la fiche du premier bureau qu’elle concerne qui en a, ceux du téléphone pour un appel ([Horaires d’ouverture](contacts.md#opening-hours)) ; sinon les horaires habituels des bureaux (du lundi au vendredi, de 09:00 à 17:00, sauf si vous les changez dans le ⚙ de la page Tâches). Son panneau dit lesquels elle suit et de qui, avec ce qui est vrai maintenant (« Centre des impôts : ouvert jusqu’à 12:00 »), ses horaires jour par jour, **Sa fiche** et **Appeler**. Un appel ou une sortie à qui l’on donne un bureau dont la fiche a des horaires est coché **Demande un bureau ouvert** tout seul, comme ceux déjà liés à un bureau quand vous donnez pour la première fois des horaires à sa fiche ; décochez-le et il le reste, son panneau disant qu’il ne les suit pas, avec **Les suivre**. Sur la fiche d’un bureau, **Rappeler…** crée une telle tâche en un appui.

### Si vous en avez envie, et quand vous le direz {#if-you-want-and-when-you-say-so}

Une tâche étiquetée `joy` (ce mot anglais, tel quel) est offerte sous **Si vous en avez envie**, jamais proposée comme étape suivante. Une tâche étiquetée `someday` (de même) attend à la fin de la liste, sous **Quand vous le direz**. Aucune des deux ne prend de place dans le plan.

### Le plan {#the-plan}

- **L’ordre** : une tâche ne passe jamais avant ce qu’elle attend. Des tâches qui s’attendent en boucle sont signalées, calmement : « Ces étapes s’attendent l’une l’autre : … L’une d’elles doit passer d’abord. »
- **L’étape suivante**, parmi les tâches libres de commencer : celle que vous avez commencée ; puis celle dont la date vient le plus tôt, en comptant le travail qui attend derrière elle ; puis votre propre ordre ; puis celle qui en libère le plus ; puis la plus petite.
- **Un rendez-vous et ses étapes** : une tâche peut préparer un rendez-vous (« Aller chez le médecin » pour le rendez-vous « Médecin ») : dans son formulaire, **Son rendez-vous…** trouve l’événement par son titre ; dans l’Agenda, les détails d’un événement proposent **Ajouter des étapes et une liste**, qui fait une telle tâche, ou de prendre comme ses étapes la tâche faite à partir de lui (« Préparer : … »). « En faire un rendez-vous » sur une tâche qui a des étapes garde la tâche et la lie au nouvel événement. La date demandée de la tâche devient le moment où le rendez-vous commence (son jour pour une journée entière), et le suit quand il bouge, jamais avant le jour où la tâche commence. Une étape qui a son propre début le suit ; une autre attend le jour du rendez-vous, sauf si elle, une étape plus grande dont elle fait partie, ou la tâche elle-même, a une date à elle plus tôt : elle est alors libre dès maintenant, à faire d’ici là. Le rendez-vous supprimé ou annulé, la tâche et ses étapes attendent une date, et reviennent quand vous en liez un autre. × à côté du rendez-vous le détache. Une invitation ne change jamais : le lien s’écrit dans votre tâche seule. Une tâche d’une liste Google Tasks ne peut pas être liée : Google ne garderait pas le lien. Une étape peut venir **Après le rendez-vous** (son menu dans la tâche) : elle est posée après votre retour, et se dit sous **Au retour** dans la carte du rendez-vous. Une fois le rendez-vous passé, les étapes d’avant encore ouvertes sont mises de côté sans bruit, jamais marquées faites ; les étapes d’après restent, de même qu’une étape qui a sa propre date, un début ou une heure, et une étape ajoutée une fois le rendez-vous passé. Déplacé plus tard, il rend ce qu’il a mis de côté. La carte du rendez-vous liste ce qu’il a mis de côté, sous **Mis de côté après lui**, chacune avec **Reprendre**, de même que la liste des tâches avec **Faites aussi**, même une fois le rendez-vous supprimé.
- **Les étapes** d’une tâche viennent ensemble, dans l’ordre que vous leur avez donné : la première que vous pouvez faire maintenant est l’étape suivante. L’ordre ne fait jamais attendre : vous pouvez cocher d’abord une étape plus loin, et rien ne dit que ce n’était pas dans l’ordre. Pour qu’une étape en attende une autre, donnez-lui une attente. Une étape sans durée à elle compte cinq minutes, et les étapes courtes d’une même tâche qui se suivent sont placées l’une après l’autre, avec une pause après elles. Les autres programmes qui connaissent cet ordre (Nextcloud Tasks, Tasks.org) y montrent vos étapes aussi. Une tâche sans durée à elle est faite avec sa dernière étape : « Fait. « Aller chez le médecin » est fait aussi. », avec **Annuler**. Une tâche qui a sa propre durée garde sa propre coche.
- **Les jours** : chaque tâche va dans les premiers jours qui ont de la place. La place, ce sont vos heures, chaque type pour ses propres tâches : les heures de travail au travail, les heures pour vos démarches à vos démarches ; les loisirs n’ont pas d’heures : ce qui n’est que pour eux ne prend pas de place et n’attend rien ([Heures](hours.md)). Les événements en sont retirés, avec leur **Avant** et leur **Après**, et cinq minutes avant et après chacun ; pas un événement marqué libre dans son agenda (affiché comme disponible), ni une invitation que vous avez déclinée, qui restent affichés dans l’agenda ; chaque étape laisse cinq minutes après elle. L’**Avant** et l’**Après** d’une tâche prennent de la place avec elle. Vos repas, vos siestes et votre nuit sont gardés libres aussi ([Santé](health.md#meals-rest-and-sleep)). Une étape d’une heure au plus n’est jamais coupée ; une plus longue est coupée en morceaux d’au moins un quart d’heure. Une tâche avec un **Avant** ou un **Après** n’est jamais coupée : elle va entière sur un jour dont la place la tient, ou a un jour à elle. Sans aucune heure réglée, la place va du lundi au vendredi, de 09:00 à 17:00. Chaque tâche prend sa durée corrigée ([Combien de temps prennent les choses](time.md#how-long-things-take)), et chaque jour garde un peu de temps libre pour les étapes qui débordent, et une demi-heure pour vous. La place d’aujourd’hui commence maintenant, et la brume ou le brouillard la réduisent. Les jours de repos, et aujourd’hui une fois la journée close, n’en ont pas.
- **Vos dates restent les vôtres.** Les jours que donne le plan sont recalculés à chaque fois, et jamais écrits dans vos tâches. Seul ce que vous réglez est gardé : un jour de début, une date demandée, un ordre, et les heures auxquelles vous fixez des tâches, comme événements de votre agenda.
- **Toujours à jour** : le plan est refait aussitôt que quelque chose dont il dépend change (une tâche, sa durée estimée ou le temps noté pour elle, un événement, un repas ou la nuit, vos heures ou vos jours de repos, la météo du jour, **Travail fini pour aujourd’hui**, ce qu’apportent vos autres appareils ou une synchronisation), ainsi qu’au démarrage de Sioul, toutes les douze heures et à minuit.
- **Quand une date ne tiendra pas**, la tâche le dit une fois : « À ce rythme, le plan finit après le 30 octobre. La faire plus tôt, la réduire ou la confier garderait la date. » Près d’une date demandée, Maintenant dit ce qui tient : « Jusqu’au mercredi 7 octobre : environ 30 min d’étapes, 3 h de place. »

Un rappel vient, une fois, deux jours travaillés avant une date demandée (**Dates demandées : jours travaillés avant**, dans Paramètres ▸ Rappels), et quand une attente est finie (**Une attente finie**, dans le ⚙ de la page Tâches). Un ordinateur dit ces deux rappels quand Sioul est ouvert ou, si vous le demandez, fenêtre fermée, et une tablette les dit aussi ; un téléphone ne les dit pas, et sa carte sur l’écran d’accueil les liste à la place ([Paramètres](settings.md#reminders)).

### Ce que tient une journée {#what-a-day-holds}

Le plan apprend aussi, de vos propres journées, ce que tient une journée pour vous : en réflexion, en émotions, en anxiété, en corps et sens, et en tout. C’est une aide pour planifier, rien de plus : il ne mesure rien de votre santé et ne dit rien de vous.

- **D’où il part.** Tant que vos journées n’en disent pas plus, une journée tient ce qu’elle tenait avant : vos heures de travail habituel, et deux étapes lourdes. **Plus léger** ou **Bien plus léger**, dans le ⚙ des tâches, partent en dessous : pour reprendre après une période difficile, ou avec une maladie qui limite l’énergie.
- **D’où il apprend.** Des journées dont vous avez dit la fin ([La fin de la journée](#the-end-of-the-day)) : de trop, à peu près bien, trop vide. Une journée que vous n’avez pas dite ne compte pour rien ; elle n’est jamais prise pour légère. Ce qu’a tenu chaque journée se compte avec les coûts que vous avez donnés, ou ce que vous avez ressenti quand vous avez dit **Comment ça s’est passé ?**, multipliés par le temps que cela a pris, une demi-heure au moins pour chaque chose.
- **Comment il bouge.**
    - Une journée dite **de trop** après une journée pleine abaisse aussitôt ce que tient une journée, d’un cinquième, sur ce qui était plein.
    - Il ne monte qu’après une semaine de journées pleines qui se sont bien passées, d’un dixième au plus.
    - Trois journées de trop en une semaine le gardent où il est pour un temps.
    - Aucune journée n’est planifiée plus lourde que la plus lourde qui s’est bien passée dans le dernier mois, et un peu plus.
    - Les journées légères qui se sont bien passées disent seulement « au moins cela » : elles ne l’abaissent jamais.
- **Comment le plan s’en sert.** Chaque journée est remplie un peu en dessous de ce qu’elle tient, après ses rendez-vous. Les jours avant et après un rendez-vous lourd en tiennent moins. Une étape trop lourde pour ce que tient encore une journée va à un autre jour ; une plus lourde que n’importe quelle journée a un jour à elle.
- **Des journées égales**, dans le ⚙ des tâches : la charge de la semaine répartie pour que chaque jour en tienne à peu près autant, plutôt que des journées pleines et d’autres vides. Désactivé sauf si vous l’activez. Avec une maladie qui limite l’énergie, voir aussi [Santé](health.md#even-days).
- **Ce qui recharge** a aussi un minimum, appris des journées que vous avez dites à peu près bien. Les moments de temps pour vous restent quoi qu’il soit, et la fin de la journée dit en mots si la journée a rechargé.
- **En mots seulement.** Quand une règle change aujourd’hui, une ligne au-dessus de la journée dit pourquoi : « Aujourd’hui tient un peu moins : hier était trop après une journée pleine. » Jamais un nombre, un pourcentage, une jauge ni du rouge.

Comment chaque règle est réglée, quels nombres viennent de la recherche et lesquels sont des suppositions encore à vérifier : [les notes de conception (en anglais)](https://sioul.aurelienpierre.com/dev/capacity.html).

### Routines {#routines}

Une **routine** est une suite que vous refaites souvent, dans le même ordre : se préparer à sortir, commencer la journée de travail, vos heures de démarches. Vous en écrivez les étapes une fois, chacune avec ses minutes ; Sioul les joue ensuite une à une sur un minuteur et dit l’étape suivante avant qu’elle vienne : l’ordre et l’heure ne sont plus à garder en tête. Des adultes autistes qui ont du mal à démarrer et à changer d’activité citent les routines parmi ce qui aide, « pour ne pas avoir à y penser autant » (Buckle et al. 2021). Une routine n’est pas une tâche : rien n’est planifié, compté ni en retard, et vous pouvez vous arrêter à n’importe quelle étape.

**Routines**, en haut de la page des tâches, les liste ; une nouvelle s’écrit une étape par ligne, avec ses minutes : « 10 min Ouvrir le Porche », « Faire un thé 5 ».

Une routine se joue dans une petite fenêtre au premier plan (sur un téléphone, par-dessus la page, dans son coin en bas à droite, et s’efface le temps d’écrire un message) : l’étape, son temps qui se vide d’une couleur neutre, « Ensuite : … », et la routine en points. **Fait**, **Ouvrir** (ce que l’étape ouvre), **+5 min**, **Passer**, **Pause**, **Arrêter**. Rien de tout cela n’est compté.

Quand le temps d’une étape est fini, la suivante ne commence seule que si la routine le dit. Sinon elle attend, et demande sans un son : « Son temps est fini : fait, ou quelques minutes de plus ? »

**Le créneau des démarches** est une routine faite de ce qui est là maintenant : le Porche, l’étape suivante du plan, et une ligne pour revenir.

### Sons {#sounds}

Le bouton des sons, dans la ligne d’état, joue au choix, jamais de lui-même :

- **Pour se concentrer** : bruit blanc, rose ou brun ;
- **La nature, faite ici** : les vagues sur une plage, la pluie, le vent dans les arbres, les grillons la nuit, un orage au loin, les oiseaux à l’aube ; les vagues, le vent, l’orage et les oiseaux réglés sur de vrais enregistrements. Le bruit et la nature sont faits pendant qu’ils jouent : ils ne bouclent jamais, chaque écoute est nouvelle, et chaque son change lentement au fil des minutes ;
- **Vos enregistrements** : tout son mis dans un dossier `sounds` de vos notes (en Ogg, Opus, FLAC ou WAV, qui bouclent sans blanc).

Un seul à la fois, en boucle sans raccord audible, avec un fondu de cinq secondes au début et à la fin. Le bruit a un peu aidé l’attention des personnes ayant des traits de TDAH, et l’a un peu gênée chez les autres (Nigg et al. 2024) : il est proposé, pas imposé. D’une étude à l’autre, les sons de la nature ont fait baisser le stress et amélioré l’humeur (Buxton et al. 2021).

### Les réglages des tâches {#the-tasks-settings}

Le ⚙ en haut de la page :

- **Quand les bureaux sont ouverts**.
- **Types de tâches** : renommés, retirés ou ajoutés ; les tâches gardent le type qu’elles ont.
- **Catégories** : renommées sur toutes les tâches qui les ont, ou retirées de toutes.
- **Icônes et couleurs des catégories** : chaque catégorie peut montrer une icône avant son nom, et une couleur si vous en voulez une (**Icône et couleur…**, le même bloc que pour les thèmes du courrier). Les tâches et les événements partagent leurs catégories : une catégorie a la même allure dans les deux ; « Admin » et « admin » n’en font qu’une.
- **Listes de tâches** : chaque liste qui ne contient que des tâches, et sous elle d’où elle vient : votre compte et son serveur, celle de Sioul sur vos appareils, ou un compte qui n’est plus dans Sioul ; et quelle extension y met ses ensembles, s’il y en a une. La vôtre se renomme ici et sur son serveur à la prochaine synchronisation, avec Annuler. **Supprimer…** ouvre une fiche qui dit combien de tâches elle contient et ce que son serveur en garde, et propose de les déplacer d’abord vers une autre de vos listes, ou de les supprimer avec elle ; une copie de la liste est mise de côté avant qu’elle parte, le chemin du retour, dans Agenda ⚙ ▸ **Copies des agendas supprimés** ([Vos agendas sur leurs serveurs](agenda.md#agendas-on-their-servers)). Une liste de cet appareil seul part de tous vos appareils. Une liste que quelqu’un d’autre partage avec vous a **Ne plus l’afficher…** à la place, et celle d’un compte que vous n’avez plus est supprimée de cet appareil seulement. **Nouvelle liste de tâches…** en crée une, sur le compte que vous choisissez, sous le nom que vous tapez. Un agenda qui prend aussi des événements se renomme et se supprime avec les agendas, dans Agenda ⚙ ▸ **Vos agendas**, et n’est pas listé ici ; à qui est une liste, à quoi elle sert et qui la voit restent là aussi, et une liste qui ne prend que des tâches s’y renomme et s’y supprime aussi depuis ses Détails….
- **Une tâche sans durée compte** tant de minutes : 30 sauf si vous le changez, de 5 à 240.
- **Les nouvelles tâches vont dans** : la liste sur laquelle s’ouvre le formulaire d’une nouvelle tâche (une autre peut s’y choisir), et où vont les nouvelles tâches des agents d’IA. La liste décide qui peut voir une tâche, puisqu’une liste peut être partagée.
- **Ce à quoi sert une nouvelle tâche** : *Selon les heures, dans ce que permet sa liste* (sauf si vous le changez) ou *Selon sa liste* ([Une nouvelle tâche](#a-new-task)).
- **Les créneaux vont dans** : l’agenda des tâches que vous fixez à une heure ; sauf si vous en choisissez un, l’agenda où vont les nouveaux événements (« Tâches planifiées » à côté de la liste de chaque tâche si vous en avez un d’avant ; pour une liste gardée sur cet appareil seulement, un agenda de cet appareil seul), sinon le moment reste sur la tâche même. Sioul n’en crée jamais de lui-même.
- **Une alarme dans chaque créneau** : désactivée sauf si vous l’activez ; cinq minutes avant lui, dans les créneaux faits ou déplacés à partir de là.
- **Une attente finie** : quand une attente après une étape faite est finie (une réponse due), un rappel discret, une fois, quand le travail est là. Activé sauf si vous le désactivez.
- **Ce que tient une journée** ([plus haut](#what-a-day-holds)) :
    - **Partir de** : *Comme maintenant*, *Plus léger* ou *Bien plus léger* ;
    - **Jours dont le plan apprend** : 28 sauf si vous changez, de 14 à 90 ;
    - **Des journées égales** : désactivé sauf si vous l’activez ;
    - **Du temps pour vous** : activé sauf si vous le désactivez.
- **Ce qui est du travail** et **Ce qui est à vous** : les catégories qui disent à quoi sert une tâche ([Heures](hours.md)).
- **Code**, en dernier, seulement là où le connecteur GitHub propre à Sioul (Sioul 0.1.0 et avant) était activé : « GitHub vient désormais par une extension. », avec **Activer**, qui apporte les mêmes tâches dans la même liste, avec le jeton que Sioul garde déjà (si cette connexion échoue, hors ligne par exemple, **Se connecter…** de l’extension reprend ce jeton). D’ici là, ces tâches restent telles quelles et ne sont plus mises à jour. Les tickets et pull requests de GitHub viennent désormais par [son extension](settings.md#extensions), dans une liste que vous choisissez.

### Une date demandée et son heure {#a-date-asked-and-its-hour}

Une date demandée est un jour, et elle peut avoir une heure : le champ à côté de **Date demandée** dans le formulaire. Il dit **Sans heure** tant que vous n’en donnez pas, et ce mot est le bouton pour y revenir. Une date ne reçoit jamais une heure que vous ne lui avez pas donnée. Un champ **Peut commencer le** ou **Date demandée** vide montre un exemple, 2026-10-05, se tape depuis sa première place où que vous cliquiez, et ouvre son mois sur aujourd’hui ([Un jour et une heure](agenda.md#a-day-and-an-hour)).

- Une heure veut dire « fait pour cette heure-là ». Elle ne tient aucun temps et ne dessine aucun bloc : « Pour le 30 octobre, 16:00 : encore trois semaines ». Le plan place la tâche avant elle, et le rappel la dit.
- Quand une date tombe avant le début de la tâche, ou au même moment, le formulaire le dit et ne garde rien tant que vous n’avez pas changé l’un des deux. Un début et une date le même jour tiennent : la journée contient les deux.
- Une liste sur Google Tasks ne garde que le jour (« the time portion of the timestamp is discarded », dit sa documentation) : son formulaire ne propose pas d’heure.

### Une tâche avant un événement {#a-task-before-an-event}

Dans le formulaire d’une tâche, **Son rendez-vous…** trouve un événement par quelques mots de son titre, dans tous les agendas, celui d’une personne aussi. Chaque ligne dit son agenda. Un événement qui se répète vient par ses trois prochaines dates, chacune disant « mar. 10 nov. 11:00 » : un clic lie la tâche à cette date. Une invitation à quelques dates seulement de la réunion de quelqu’un d’autre aussi.

- La tâche se lit alors « Avant : Réunion d’équipe, mar. 10 nov. 11:00 », et la carte de cette date la range sous **À faire avant**, cette date seule. Plusieurs tâches peuvent venir avant une même date.
- Sa date demandée devient le début de cette date, et la suit si elle bouge. Une date que vous lui donnez vous-même tient, et le lien reste.
- Seule la tâche est écrite. Le fichier de l’événement reste tel quel : les invités d’une réunion n’entendent rien, et un agenda que vous lisez seulement peut avoir des tâches avant ses événements.
- Une fois cette date passée, la tâche pas faite, elle reste ouverte et se lit « Était avant : … ». Rien ne la marque, rien ne la compte, et elle ne bouge jamais d’elle-même. Un bouton, **Le suivant : jeu. 12 nov.**, la déplace. Une date annulée, ou disparue parce que la série a changé d’horaire, se dit de la même façon : la tâche garde sa date, **Le suivant** est proposé, et rien n’est supprimé.
- Liée à un événement d’une seule date, une tâche prend aussi le début de cet événement comme date, avec son heure. Une tâche liée avant cela garde la date qu’elle a.
- Une liste sur Google Tasks ne garde aucun lien : son formulaire n’en propose pas.
- Il n’y a pas de « à chaque fois » : une tâche liée à une date d’une série reste avec cette date jusqu’à ce que vous la déplaciez.

### Ailleurs dans Sioul {#elsewhere-in-sioul}

- **Un agent d’IA que vous connectez** ([Avec un agent d’IA](ai-agent.md)) peut lire vos tâches, en ajouter et les marquer faites, dans les fichiers de cet appareil ; quand vous le demandez, il les change aussi, les supprime ou les déplace, avec leurs étapes et leur liste à cocher, chaque changement dit dans la fenêtre avec **Annuler**. Il ne voit les tâches d’un projet qu’une fois ce projet ouvert aux agents. Ce qu’il fait de ce qu’il lit dépend de l’agent.
- **En ligne de commande** : `sioul tasks` et `sioul focus` font ce que fait la page ([plus bas](#from-the-command-line)).

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

- Une seule étape suivante, petite, avec un quand : les plans « Quand X, je fais Y » augmentent le passage à l’acte (Gollwitzer & Sheeran 2006). Trop d’options pèsent surtout quand choisir est difficile (Chernev, Böckenholt & Goodman 2015).
- Rien en retard : se pardonner d’avoir procrastiné a réduit la procrastination ensuite (Wohl, Pychyl & Bennett 2010).
- Découper une tâche permet de la commencer, et rend son estimation plus juste (Kruger & Evans 2004).
- Le temps rendu visible, sans tic-tac : un entraînement avec minuteurs visuels et plannings a aidé des enfants avec un TDAH à gérer le temps, le tout testé ensemble (Wennberg et al. 2018).
- Une ligne pour noter où l’on s’est arrêté libère l’esprit pour la suite (Leroy & Glomb 2018).
- Un jour et une heure au clavier seul ou au pointeur seul : aucune étude ne compare les façons de régler une heure, le panneau est donc une déduction, appuyée sur ce que demandent les WCAG 2.2 ([constat 71, en anglais](https://sioul.aurelienpierre.com/dev/research.html)).
- Certains jours, on peut moins, et il n’y a que vous pour savoir lesquels (Raymaker et al. 2020 ; Chen, Meng & Nie 2026).
- Clore le travail en donnant une place à ce qui reste aide à le laisser le soir (Smit 2016), et une liste pour le lendemain écrite au coucher a aidé à s’endormir plus vite (Scullin et al. 2018). Une réponse par jour sur la façon dont il s’est passé est ce qu’il faut à un plan pour apprendre ce qu’une journée peut tenir, plutôt que ce que vous faites d’habitude.

- Une tâche avant un événement n’écrit rien dans l’événement, parce qu’un serveur dit à chaque invité tout changement d’une réunion (RFC 6638). Aucune norme ne nomme une date d’un événement répété dans un lien (RFC 5545, RFC 9253) : la tâche le porte, sur une ligne propre à Sioul, et écrit sa date en clair, là où tout programme CalDAV la lit. Qu’aucun programme ne perde cette ligne, ou ce qu’il fait s’il la perd, n’a pas été testé.
- Une date passée ne déplace rien d’elle-même : une tâche porte sur cette réunion-là, et laquelle vient ensuite, c’est à vous de le dire. C’est une règle de conception de Sioul, pas un résultat : aucune étude n’a été trouvée là-dessus.
- Une vue complète sert à gérer, aussi ne cache-t-elle rien ; seul l’onglet calme, Maintenant, suit vos heures. Une règle de conception de Sioul aussi : se battre avec une page pour tout voir pèse plus que de tout voir.

Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 6 à 23, 71, 72 et 73.

## Comparé à d’autres applications {#compared-with-other-apps}

En octobre 2026, d’après la documentation de chaque application ; les deux lignes sur les étapes d’une tâche, en novembre.

✓ documenté ; **en partie**, avec une note ; ✗ introuvable dans la documentation de l’application (pour Sioul : pas fait) ; ? pas confirmé ; — sans objet. La colonne de Sioul a été vérifiée dans son code.

Things 3 et OmniFocus, qui ne tournent que sur les appareils d’Apple (OmniFocus aussi sur le web), sont décrits en une phrase chacun sous le premier tableau. Ce que font les autres programmes CalDAV des attentes entre tâches est [côté technique](#waits-in-other-caldav-programs).

**Vos tâches**

| | Sioul | Todoist | TickTick | Microsoft To Do | Tasks.org |
|---|---|---|---|---|---|
| Une étape suivante, avec pourquoi elle vient maintenant | ✓ | ✗ | en partie¹ | en partie² | ✗ |
| Des tâches qui en attendent d’autres | ✓ | ✗³ | ✗ | ✗ | ✗⁴ |
| Un jour de début, distinct de la date demandée | ✓ | ✗⁵ | en partie⁶ | ✗ | ✓ |
| Planifie votre journée de lui-même | ✓ | ✗ | en partie⁷ | ✗ | ✗ |
| Une tâche en une ligne tapée | en partie (ses étapes, et la ligne de commande) | ✓ | ✓ | en partie⁸ | en partie⁹ |
| Vues en tableau et en frise chronologique | ✓ | en partie¹⁰ | ✓¹¹ | ✗ | ✗ |
| Un minuteur de concentration | ✓ | ✗¹² | ✓ | ✗ | en partie¹³ |
| Rien de compté contre vous : ni retard en rouge, ni points | ✓ | ✗¹⁴ | ✗¹⁵ | ? | ✗¹⁶ |
| Une revue de fin de journée | ✓ | ✗ | en partie¹⁷ | ✗¹⁸ | ✗ |
| Des rappels selon le lieu | ✗ | ✓¹⁹ | ✓²⁰ | ✗²¹ | ✓ |
| Listes partagées, tâches confiées à d’autres | en partie²² | ✓ | ✓ | ✓ | en partie²³ |
| Des tâches standard sur un serveur que vous choisissez (CalDAV) ; logiciel libre | ✓ | ✗ | ✗²⁴ | ✗²⁵ | ✓ |
| Des tâches chiffrées de bout en bout quand elles se synchronisent | en partie²⁶ | ✗²⁷ | ✗²⁷ | ? | en partie²⁸ |
| Des étapes dans une tâche | ✓²⁹ | ✓³⁰ | ✓³¹ | ✓³² | ✓³³ |
| Une tâche montre sa prochaine étape, pas toutes ses étapes | ✓³⁴ | ✗³⁵ | ?³⁶ | ✗³⁷ | ?³⁸ |

1. Les « Suggested Tasks » rangent les tâches en quatre groupes où choisir : ajoutées récemment, reportées, en retard depuis longtemps, à venir.
2. Les suggestions de « Ma journée », où choisir ; qu’une raison soit donnée n’est pas confirmé.
3. Seulement par un module d’un tiers, listé dans son annuaire.
4. Demandé sur son outil de suivi depuis 2020.
5. « Todoist does not support start dates that hide your tasks until their start date is due. »
6. Une tâche peut avoir une heure de début et une heure de fin (Premium) ; elle n’est pas cachée jusque-là.
7. Son assistant d’IA peut placer des tâches dans votre temps libre quand vous le demandez, et ne change rien avant que vous confirmiez (Premium).
8. Les mots-dièse deviennent des étiquettes ; les dates tapées dans le titre ne sont pas confirmées.
9. Étiquettes, priorité et dates simples, d’après son propre code ; une lecture plus complète est une demande ouverte.
10. Un tableau, et un calendrier dans l’offre Pro ; pas de frise.
11. La frise (Timeline) est une vue Premium.
12. Sa propre page renvoie à d’autres applications pour un minuteur.
13. Un minuteur par tâche qui note le temps passé ; pas de Pomodoro.
14. Les dates dépassées en rouge ; des points Karma perdus pour les tâches en retard de cinq jours (Karma peut se désactiver).
15. Un groupe « En retard » ; des points de réussite peuvent se perdre quand des tâches sont retardées.
16. Un filtre « En retard » ; les dates dépassées dans la couleur des erreurs (d’après son propre code).
17. Un rappel quotidien pour faire le point et planifier, et un « Summary » de ce qui a été fait.
18. « Ma journée » se vide à minuit ; il n’y a pas de revue.
19. Dans l’offre Pro, sur téléphone.
20. Sur téléphone (son aide dit iOS et Android ; sa page de fonctions dit iOS seulement).
21. Demandé sur le forum de Microsoft lui-même depuis 2019.
22. Les tâches d’un enfant, chacune prise par vous ou par l’autre parent, à qui Sioul le demande ([Agenda, Les événements des enfants](agenda.md#childrens-events)) ; pas d’autre liste partagée, ni de répartition.
23. Des listes partagées par son nuage, ou par un serveur Nextcloud, ownCloud ou sabre/dav ; pas de répartition.
24. Il peut montrer des agendas CalDAV ; ses propres tâches ne sont pas offertes en CalDAV.
25. Les tâches vivent dans Exchange Online.
26. Une liste gardée sur cet appareil voyage scellée entre vos appareils ; une liste sur votre serveur CalDAV y est gardée comme le veut la norme, envoyée par une connexion chiffrée mais lisible par qui gère le serveur.
27. Chiffrées pendant le transport et au repos sur les serveurs de l’entreprise ; le chiffrement de bout en bout n’est pas dans ses pages sur la sécurité.
28. Avec EteSync seulement.
29. Sioul : des étapes dans un ordre à vous ; une étape peut se découper en étapes à elle.
30. Todoist : des sous-tâches, sur quatre niveaux de retrait.
31. TickTick : des sous-tâches, sur cinq niveaux, chacune avec ce qu’a une tâche ; de simples éléments à cocher dans la description aussi (son billet de décembre 2020).
32. Microsoft To Do : des Étapes dans une tâche (son billet de juin 2018).
33. Tasks.org : « infinite-depth subtasks ».
34. Sioul : une tâche avec des étapes tient en une ligne, « prochaine étape : Se brosser les dents », et sa flèche montre le reste. Repliée, la ligne ne compte rien ; ouverte, elle dit combien d’étapes restent.
35. Todoist : un nombre de sous-tâches, qui les ouvre toutes.
36. TickTick : sa page d’aide sur les tâches à plusieurs niveaux n’a pas pu être lue ; un résumé de recherche dit que l’avancement se calcule d’après les éléments à cocher.
37. Microsoft To Do : sous le nom, combien d’étapes il y a et combien sont faites (son billet de juin 2018).
38. Tasks.org : son propre site ne nomme que les sous-tâches.

Things 3 garde une date de début à part de l’échéance, n’a pas de points, et pas de dépendances : son propre conseil pour une tâche bloquée est une étiquette « Waiting ». OmniFocus a des projets séquentiels, où seule la première action est disponible et les suivantes attendent, des dates de report et prévues à part des échéances, et une synchronisation chiffrée de bout en bout ; les éléments en retard s’affichent en rouge.

Things 3 a des listes à cocher dans une tâche, et des titres dans un projet. Rappels d’Apple permet des sous-tâches à chaque rappel, avec les Rappels iCloud. Google Tasks permet jusqu’à 2 000 sous-tâches par tâche ; une tâche répétée ne peut en avoir aucune. Nextcloud Tasks gère les sous-tâches. Aucune de ces pages ne décrit une tâche montrant sa prochaine étape à la place du reste.

**Planifier votre journée**

| | Sioul | Motion | Reclaim.ai | Sunsama | Tiimo |
|---|---|---|---|---|---|
| Place vos tâches dans la journée de lui-même, autour de vos événements | ✓ | ✓ | en partie¹ | en partie² | ✗³ |
| Replanifie de lui-même quand quelque chose change | ✓ | ✓ | ✓ | en partie⁴ | ✗⁵ |
| Des heures pour chaque type de travail (travail, personnel…) | ✓ | ✓ | ✓ | ✓ | ✗ |
| De la place gardée pour les repas, les pauses et le repos | ✓⁶ | en partie⁷ | ✓⁸ | en partie⁹ | ✗ |
| Des tâches qui en attendent d’autres | ✓ | ✓ | ✗ | ✗ | ✗ |
| Une étape suivante, avec pourquoi elle vient maintenant | ✓ | en partie¹⁰ | en partie¹¹ | ✗ | en partie¹² |
| Un plan plus léger les jours difficiles | ✓¹³ | ? | en partie¹⁴ | en partie¹⁵ | en partie¹⁶ |
| Apprend combien de temps vos tâches prennent vraiment | ✓ | ✗ | ✗ | ✓ | ✗ |
| Une revue de fin de journée | ✓ | ✗ | en partie¹⁷ | ✓ | en partie¹⁸ |
| Dates manquées et tâches non faites jamais comptées ni montrées en rouge | ✓ | ✗¹⁹ | ? | ✗²⁰ | ✗²¹ |
| Un minuteur visuel ; des routines jouées pas à pas | ✓ | ✗ | ✗ | en partie²² | ✓ |
| Logiciel libre ; vos données sur vos appareils et vos serveurs (CalDAV) | ✓ | ✗²³ | ✗²³ | ✗²³ | ✗²³ |

1. Reclaim 1.0 place les tâches. Reclaim 2.0, par défaut pour les nouveaux comptes depuis mai 2026, recommande des tâches et ne place que des blocs de concentration, d’habitudes et de marge.
2. Sur demande, pour une tâche ou plusieurs, dans vos plages horaires et autour de vos événements.
3. Son Co-planner propose des heures que vous enregistrez ; la planification entièrement automatique a été écartée à dessein.
4. Seulement ses propres blocs de tâches, quand ils se chevauchent ou finissent tôt ; les réunions ne bougent jamais.
5. Quand vous le demandez au Co-planner.
6. Vos repas, vos siestes et votre nuit, une pause après chaque étape, un quart d’heure après une étape lourde, et deux moments de temps pour vous.
7. « A 15-minute break every 2 hours » et le temps de trajet ; le déjeuner comme un événement fixe.
8. Une habitude de déjeuner dans une plage, des pauses entre les tâches, de quoi souffler après les réunions, des marges pour les trajets.
9. Un battement avant chaque tâche planifiée et des rappels de pause ; pas de règle pour le déjeuner ni pour les trajets.
10. Son agenda montre ce qui vient ensuite ; des raisons ne sont données que pour les tâches qu’il n’a pas pu placer.
11. Reclaim 2.0 suggère trois à cinq tâches « Relevant Now », sans raison pour chacune.
12. Son Co-planner suggère une tâche à faire maintenant.
13. Vous dites comment est la journée (clair, brume ou brouillard), et ce que tient une journée s’apprend de ce que vos soirées disent des journées.
14. Vous pouvez demander à son assistant quelque chose de plus léger.
15. Une limite de charge quotidienne en heures, avec des avertissements.
16. Son Co-planner demande où en est votre énergie ; un journal d’humeur sur iOS.
17. Une revue nocturne de l’agenda et un résumé du matin (2.0) ; un rapport hebdomadaire.
18. Un point « Review today », où vous choisissez ce qui bouge et pouvez noter votre humeur.
19. Un « Past Due » en rouge.
20. Les tâches sont reportées à minuit, avec un compteur des jours de report.
21. Des séries et des trophées, sur iOS.
22. Un minuteur de tâche, un mode concentration et une vue Pomodoro ; pas de routines pas à pas.
23. Des agendas Google, Outlook ou iCloud, pas de CalDAV ; vos données dans le nuage de l’entreprise ; un service propriétaire.

D’autres en font plus par endroits : les rappels selon le lieu, le partage et la répartition des tâches (Todoist, TickTick, Microsoft To Do) ; des tâches chiffrées de bout en bout entre les appareils (Tasks.org avec EteSync, OmniFocus) ; la pause de midi et les trajets protégés de Reclaim.ai dans des agendas partagés ; la limite de charge en heures de Sunsama ; les minuteurs visuels de Tiimo à chaque étape ; des applications sur chaque plateforme et de nombreuses intégrations (Todoist). Sioul prévient aussi, une fois, quand une date demandée ne tiendra pas, comme Motion et Reclaim 2.0 : la ligne sur le rouge et les comptes porte sur la couleur et le compte, pas sur cet avertissement.

??? info "Sources"
    Lues le 8 octobre 2026, sauf les sources sur les étapes, indiquées.

    - **Todoist, les sous-tâches**, lu le 6 novembre 2026 : <https://www.todoist.com/help/articles/introduction-to-sub-tasks-kMamDo>
    - **TickTick, sa revue de 2020**, lu le 6 novembre 2026 : <https://blog.ticktick.com/2020/12/18/ticktick-feature-review-2020/>
    - **TickTick, les tâches à plusieurs niveaux (un résumé de recherche)**, lu le 6 novembre 2026 : <https://help.ticktick.com/articles/7055782219767349248>
    - **Microsoft To Do, les Étapes (2018)**, lu le 6 novembre 2026 : <https://techcommunity.microsoft.com/blog/to-doblog/introducing-list-sharing-and-steps-in-microsoft-to-do/200109>
    - **Tasks.org**, lu le 6 novembre 2026 : <https://tasks.org/>
    - **Things 3, ses fonctions et son guide**, lu le 6 novembre 2026 : <https://culturedcode.com/things/features/>, <https://culturedcode.com/things/guide/>
    - **Rappels d’Apple, les sous-tâches**, lu le 6 novembre 2026 : <https://support.apple.com/en-us/102484>
    - **Google Tasks, les sous-tâches**, lu le 6 novembre 2026 : <https://support.google.com/tasks/answer/7675772?hl=en>, <https://developers.google.com/workspace/tasks/reference/rest/v1/tasks/move>
    - **Nextcloud Tasks**, lu le 6 novembre 2026 : <https://github.com/nextcloud/tasks>
    - **Todoist**, les articles de son centre d’aide sur les dates de début, les dates et heures, Karma, les créneaux, l’ajout rapide, la vue en tableau et les rappels selon le lieu, sa page sur le Pomodoro, la fiche du module Ganttify et ses offres : <https://www.todoist.com/help/articles/does-todoist-support-start-dates-qhqlgZhk>, <https://www.todoist.com/help/articles/introduction-to-dates-and-time-q7VobO>, <https://www.todoist.com/help/todoist/features/introduction-to-karma-OgWkWy>, <https://todoist.com/help/articles/time-blocking-in-todoist-d6Pf1uTpc>, <https://www.todoist.com/help/articles/use-task-quick-add-in-todoist-va4Lhpzz>, <https://www.todoist.com/help/articles/use-the-board-layout-in-todoist-AiAVsyEI>, <https://www.todoist.com/productivity-methods/pomodoro-technique>, <https://www.todoist.com/help/articles/use-location-reminders-in-todoist-uGcwH2AJ6>, <https://www.todoist.com/integrations/apps/ganttify>, <https://www.todoist.com/help/account-and-billing/plans/todoist-plans-pricing-and-billing-faq-Vq2z0HWL6>
    - **TickTick**, son centre d’aide (ses 96 articles parcourus) et sa page des offres : <https://help.ticktick.com/articles/7401564165023727616>, <https://help.ticktick.com/articles/7055782010496745472>, <https://help.ticktick.com/articles/7503016104470511616>, <https://help.ticktick.com/articles/7055782381696843776>, <https://help.ticktick.com/articles/7082302534169133056>, <https://help.ticktick.com/articles/7056594711640801280>, <https://help.ticktick.com/articles/7055782395743567872>, <https://help.ticktick.com/articles/7209388126463066112>, <https://ticktick.com/upgrade>
    - **Microsoft To Do**, les pages d’aide de Microsoft sur « Ma journée », To Do dans Outlook, une tâche glissée dans le calendrier, la répartition dans les listes partagées, et la demande de rappels selon le lieu sur le forum de Microsoft : <https://support.microsoft.com/en-us/todo/my-day-and-suggestions>, <https://support.microsoft.com/en-us/outlook/calendar/manage-tasks-with-to-do-in-outlook>, <https://support.microsoft.com/en-us/outlook/calendar/drag-a-task-to-your-calendar-with-to-do-in-outlook>, <https://support.microsoft.com/en-us/todo/assign-tasks-in-shared-lists>, <https://support.microsoft.com/en-us/todo/welcome-to-microsoft-to-do>, <https://techcommunity.microsoft.com/discussions/to-doinsiders_android/feature-request-location-based-reminders/401454>
    - **Tasks.org**, sa documentation sur la synchronisation et les lieux, ses prix, son billet sur les listes partagées, son outil de suivi et son code source : <https://tasks.org/docs/sync>, <https://tasks.org/docs/location>, <https://tasks.org/pricing>, <https://tasks.org/blog/shared-lists-are-coming>, <https://github.com/tasks/tasks/issues/1202>, <https://github.com/tasks/tasks>
    - **Things 3**, les articles d’aide de Cultured Code : <https://culturedcode.com/things/support/articles/2803579/>, <https://culturedcode.com/things/support/articles/2237050/>
    - **OmniFocus**, le manuel de référence d’OmniFocus 4, version 4.9.3 (« Project Type », « Dates and Times », « Encrypted Sync », « Overdue ») : <https://support.omnigroup.com/documentation/omnifocus/universal/4.9.3/en/print>
    - **Motion**, tout son centre d’aide (176 pages, depuis son index), dont le fonctionnement de la planification automatique, les étapes et blocages des projets, les états des tâches, et ses prix et téléchargements : <https://www.usemotion.com/help/llms.txt>, <https://www.usemotion.com/help/time-management/auto-scheduling/reference-auto-scheduling/how-auto-scheduling-works-behind-the-scenes>, <https://www.usemotion.com/help/project-management/projects/reference-projects/project-stages-and-blockers>, <https://www.usemotion.com/help/project-management/task/reference-tasks/task-states-and-task-types>, <https://www.usemotion.com/pricing>, <https://www.usemotion.com/download>
    - **Reclaim.ai**, tout son centre d’aide (223 articles, depuis son index), dont la présentation des tâches de la version 2.0, les heures et les marges, et ses prix : <https://help.reclaim.ai/llms.txt>, <https://help.reclaim.ai/en/articles/16558552-reclaim-2-0-tasks-overview>, <https://help.reclaim.ai/en/articles/3600766-set-your-working-meeting-personal-custom-hours>, <https://help.reclaim.ai/en/articles/4281992-buffer-time-overview-travel-decompression-and-tasks-habit-breaks>, <https://reclaim.ai/pricing>
    - **Sunsama**, son manuel (105 pages), dont les créneaux, la planification quotidienne, les durées prévues et réelles, le report des tâches, et ses prix : <https://help.sunsama.com/>, <https://help.sunsama.com/docs/usage-guides/timeboxing/timeboxing-auto-scheduling>, <https://help.sunsama.com/docs/usage-guides/daily-planning>, <https://help.sunsama.com/docs/usage-guides/tasks/planned-and-actual-times>, <https://help.sunsama.com/docs/getting-started/basics/task-rollover-and-recurring-tasks-the-basics>, <https://www.sunsama.com/pricing>
    - **Tiimo**, sa FAQ et ses guides, son article sur la conception du Co-planner, et sa page sur les séries : <https://www.tiimoapp.com/faq>, <https://www.tiimoapp.com/resource-hub/ai-co-planner-design>, <https://www.tiimoapp.com/faq/focus-timer>, <https://www.tiimoapp.com/product/streaks>

**Une heure sur une date demandée**

En novembre 2026, d’après les pages de chaque éditeur ; « résumé » veut dire un résumé de cette page par un moteur de recherche, pas la page lue.

| | Une heure sur la date | Ce qu’elle fait |
|---|---|---|
| Sioul | un jour par défaut, une heure quand vous en donnez une | « fait pour cette heure-là » : le plan place la tâche avant elle ; un jour seul ne reçoit jamais d’heure |
| [Google Tasks](https://developers.google.com/workspace/tasks/reference/rest/v1/tasks) | aucune : « the time portion of the timestamp is discarded » | `due` est le jour où la faire, et « doesn’t represent the deadline of the task » |
| [Apple Rappels](https://support.apple.com/en-us/102484) (résumé) | une date, ou une date et une heure | une date sans heure notifie à 9:00 par défaut |
| [Todoist](https://www.todoist.com/help/articles/introduction-to-reminders-9PezfU) (résumé) | une date, ou une date et une heure | une heure peut ajouter un rappel automatique, avec son avance dans les réglages |
| [Things](https://culturedcode.com/things/support/articles/2803579/) (résumé) | une date de début et une échéance à part, un rappel à une heure à part | une tâche à échéance reste active ; une date de début l’avance |
| [Microsoft To Do](https://support.microsoft.com/en-us/todo/add-due-dates-and-reminders-in-microsoft-to-do) (résumé) | une date d’échéance, et un « Me le rappeler » à une date et une heure à part | |
| [Reclaim](https://help.reclaim.ai/en/articles/12304458-carve-out-time-for-work-with-tasks) (résumé) | une date d’échéance veut dire finir avant cette date | il réserve des blocs avant elle |
| [Morgen](https://www.morgen.so/guides/the-starter-guide-to-morgen-tasks) (résumé) | un bloc prévu peut se placer avant la date d’échéance | [une échéance répétée](https://www.morgen.so/guides/recurring-due-dates) crée une nouvelle tâche une fois faite |

**Une tâche liée à un événement**

| | Le lien | Un événement qui se répète |
|---|---|---|
| Sioul | la tâche porte le lien et sa date ; l’événement n’est jamais écrit | une date de la série, qui tient quand elle bouge ; passée, la tâche reste ouverte, et un bouton la déplace |
| [Akiflow](https://product.akiflow.com/p/assign-todos-to-meetings) | des utilisateurs le demandent sur son tableau, sans statut affiché | la demande vise une occurrence ou la série ; un créneau à l’heure de l’événement « doesn’t move when the event does » |
| [L’API de Google Tasks](https://developers.google.com/workspace/tasks/reference/rest/v1/tasks) | aucun champ ne lie une tâche à un événement | sans objet |
| [Pinwork](https://pinwork.app/articles/add-task-to-apple-calendar-while-creating-it/) (résumé) | une tâche répétée écrit un événement pour son occurrence en cours et garde la règle sur la tâche | le sens inverse, avec la même idée d’une à la fois |
| [RFC 5545](https://icalendar.org/iCalendar-RFC-5545/3-8-4-5-related-to.html) | RELATED-TO nomme un UID | [RECURRENCE-ID](https://icalendar.org/iCalendar-RFC-5545/3-8-4-4-recurrence-id.html) désigne une occurrence, et RELATED-TO n’a aucun moyen de s’en servir |
| [RFC 9253](https://www.rfc-editor.org/rfc/rfc9253.html) | ajoute FINISHTOSTART et d’autres, GAP et LINK | elle ne mentionne pas RECURRENCE-ID |

## Côté technique {#for-technical-readers}

### Dans les normes {#in-the-standards}

Chaque tâche est un `VTODO` (RFC 5545 §3.6.2) dans une liste de tâches CalDAV, un fichier chacune, changé ligne à ligne, pour que ce qu’un autre programme a écrit revienne exactement et qu’un formulaire enregistré sans changement n’écrive rien.

| Quoi | Écrit comme |
|---|---|
| Une étape d’une tâche plus grande | `RELATED-TO;RELTYPE=PARENT:<UID>`, dans l’étape |
| Sa place parmi les étapes | `X-APPLE-SORT-ORDER`, comme l’écrivent Nextcloud Tasks, Tasks.org et Rappels d’Apple |
| Une liste à cocher | des lignes d’une liste de tâches GitHub dans ses notes (`DESCRIPTION`) : `- [ ]`, `- [x]`, et `- [-]` pour pas besoin cette fois |
| Attend une autre tâche | `X-SIOUL-RELATED-TO;RELTYPE=DEPENDS-ON:<UID>` (le type de la RFC 9253 §5), dans la tâche qui attend |
| Attend, avec un délai (« la réponse vient sous deux semaines ») | `X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:<UID>`, dans la tâche qui vient d’abord (RFC 9253 §4). Écrit par `sioul tasks import`, et par **Puis attendre** dans le formulaire ; en mois, `GAP=P62D;X-SIOUL-GAP-MONTHS=2` (31 jours par mois pour les programmes qui ne connaissent pas les mois : jamais moins). Lu de tout programme sous la forme propre à la RFC 9253 aussi (`RELATED-TO`), `NEXT` aussi |
| Peut commencer le ; la date demandée | `DTSTART` (gardé aussi dans `X-SIOUL-START` là où les gestionnaires de comptes d’Android le perdraient : le même jour que sa date demandée) ; `DUE` |
| Le temps qu’elle prend | `ESTIMATED-DURATION` (draft-ietf-calext-ical-tasks) |
| Son type ; « demande un bureau ouvert » | `X-SIOUL-CONCEPT;VALUE=URI` avec une URI tag (le `CONCEPT` de la RFC 9253 §8.1, RFC 4151) |
| Son projet | `X-SIOUL-REFID` (le `REFID` de la RFC 9253 §8.3) |
| Ses notes, le courriel d’où elle vient, ses brouillons, un événement | `X-SIOUL-LINK` (le `LINK` de la RFC 9253) avec un `LINKREL` `describedby`, `via` ou `related` ; un courriel en `mid:` (RFC 2392) |
| À qui elle est assignée | `ATTENDEE;CN=<name>;DIR="urn:uuid:<the card's UID>";SCHEDULE-AGENT=CLIENT:mailto:<address>`, une ligne par personne, sans `ORGANIZER` : aucun serveur n’envoie d’invitation (RFC 6638), et les autres programmes qui montrent les personnes d’une tâche (Thunderbird, jtx Board) les montrent. Une telle tâche n’est jamais une réunion avec d’autres dans Sioul : vous et vos agents la modifiez comme toute tâche |
| Les personnes et les bureaux concernés | `CONTACT;ALTREP="urn:uuid:<l’UID de la fiche>"`, la forme standard de l’adresse d’une fiche (une URN de la RFC 9562), que les autres programmes d’agenda gardent et renvoient ; `sioul:contact/<UID>`, comme les tâches étaient écrites avant le 26 novembre 2026, lu aussi |
| Coûts, apport, notes ressenties, première estimation, temps avant et après, domaine, horaires du bureau, facturé | `X-SIOUL-COST`, `X-SIOUL-GAIN`, `X-SIOUL-FELT-COST`, `X-SIOUL-FELT-GAIN`, `X-SIOUL-ESTIMATE-FIRST`, `X-SIOUL-BEFORE`, `X-SIOUL-AFTER`, `X-SIOUL-AREA`, `X-SIOUL-OFFICE-HOURS`, `X-SIOUL-BILLABLE` |
| Fixée à une heure | un `VEVENT` dans un agenda, lié dans les deux sens : un `X-SIOUL-LINK` avec une relation en URI tag (`X-SIOUL-REL`) dans chacun, et `X-SIOUL-TASK` dans l’événement |

Les liens, les types, les projets et les attentes de la RFC 9253 sont écrits sous les noms propres à Sioul depuis le 27 octobre 2026 (`X-SIOUL-…`, avec les mêmes paramètres) : le gestionnaire de comptes des téléphones de Murena plante en envoyant ceux du standard, et change les attentes en sous-tâches ([Fonctionne avec](compatibility.md#other-apps-on-the-same-accounts)). Sioul lit les deux formes, et a réécrit une fois, dans la sienne, les tâches et les événements que vos comptes CalDAV synchronisent.

Retirer une attente dans Sioul retire aussi un `FINISHTOSTART` ou un `NEXT` qu’un autre programme a écrit pour la même paire dans l’autre tâche.

Les nouvelles listes se créent avec `MKCALENDAR` (RFC 4791 §5.3.1) et se renomment avec `PROPPATCH`. Google Tasks passe par l’API REST de Google, puisque Google ne sert aucune tâche en CalDAV.

### Les attentes dans les autres programmes CalDAV {#waits-in-other-caldav-programs}

La RFC 9253 (août 2022) a ajouté au `RELATED-TO` d’iCalendar le type `DEPENDS-ON` et quatre types de relations temporelles (`FINISHTOSTART` et ses semblables, avec un `GAP` facultatif), ainsi que trois nouvelles propriétés : `LINK`, `CONCEPT` et `REFID`. Peu de programmes de tâches s’en servent encore. cfait, un logiciel libre pour le terminal, le bureau et Android, écrit `DEPENDS-ON` depuis novembre 2025. Aucune des dix-sept applications de tâches CalDAV établies qui ont été vérifiées n’a d’attentes entre tâches, et des demandes restent ouvertes depuis des années : depuis 2003 pour Thunderbird, 2017 pour Nextcloud Tasks, 2020 pour Tasks.org. Ce qui n’a été trouvé que dans Sioul, parmi les projets examinés, c’est l’ensemble : `DEPENDS-ON` et `FINISHTOSTART` avec `GAP`, chacun dans le sens que lui donne la RFC 9253 ; `LINK`, `CONCEPT` et `REFID` ; et un plan qui s’organise autour des attentes. Depuis le 27 octobre 2026, Sioul les écrit sous ses propres noms, pour que les gestionnaires de comptes d’Android puissent les renvoyer (plus haut), et lit les lignes propres à la RFC 9253 des autres programmes.

En octobre 2026, d’après le code et l’outil de suivi de chaque programme, sans essai avec Sioul :

| Programme | Plateformes | Étapes (sous-tâches) | Attentes entre tâches |
|---|---|---|---|
| Sioul | Linux, Windows, macOS, Android | ✓ | ✓ |
| cfait | Linux, FreeBSD, Windows, macOS, Android | ✓ | ✓¹ |
| Tasks.org | Android | ✓ | ✗² |
| Nextcloud Tasks | web (dans Nextcloud) | ✓ | ✗³ |
| jtx Board | Android | ✓ | ✗ |
| OpenTasks | Android | en partie⁴ | ✗ |
| Thunderbird | Linux, Windows, macOS | ✗⁵ | ✗⁵ |
| KOrganizer, Merkuro | Linux | ✓ | ✗⁶ |
| Errands | Linux | ✓ | ✗⁷ |
| Vikunja | web | ✓ | en partie⁸ |
| Rappels d’Apple | iOS, iPadOS, macOS | ?⁹ | ✗ |

1. `DEPENDS-ON`, dans la tâche qui attend, comme Sioul l’écrivait jusqu’au 27 octobre 2026, depuis la version 0.1.7 (novembre 2025) : Sioul lit une attente faite dans cfait ; une attente faite dans Sioul, sous le nom propre à Sioul depuis, n’en est pas une pour cfait.
2. Demandé depuis 2020. Par DAVx⁵, un type de relation de la RFC 9253 a été réécrit en parent (signalé en 2023).
3. Demandé depuis 2017, et `DEPENDS-ON` nommément depuis juin 2026.
4. Dans son stockage, pas dans ses écrans ; la FAQ de DAVx⁵ dit qu’il ne semble plus développé.
5. Sous-tâches et dépendances demandées depuis 2003. Thunderbird garde telle quelle une relation qu’il ne montre pas.
6. Une demande de dépendances a été refusée comme hors sujet en 2004. KCalendarCore, sous les deux, lit chaque `RELATED-TO` comme le parent.
7. Lit chaque `RELATED-TO` comme le parent, et en réécrit une seule ligne simple quand il enregistre la tâche.
8. Des relations de blocage et de précédence dans Vikunja ; en CalDAV, il n’écrit que parent et enfant, et lit tout autre type comme un parent.
9. Des sous-tâches dans iCloud ; comment elles passent en CalDAV n’est pas documenté.

Vérifiés aussi, avec au plus des étapes et sans attentes : GNOME Evolution, GNOME Endeavour, Planify, Chiri, 2Do (ses « dépendances » sont des titres de tâches écrits dans une note), Fantastical, todoman et org-caldav. Deux petits outils récents portent aussi des dépendances en CalDAV : caldawarrior, un pont pour Taskwarrior (`DEPENDS-ON`), et tasknotes-caldav, une extension de TaskNotes pour Obsidian, qui écrit les types temporels avec `GAP` dans la tâche qui attend, à l’inverse de la RFC 9253 : Sioul lirait une telle attente à l’envers.

**Ce que les autres programmes font d’une attente.** La RFC 5545 (§3.2.15) demande à un programme qui ne connaît pas un type de relation de le lire comme `PARENT` : c’est pourquoi la plupart des applications montrent une attente comme une sous-tâche. KCalendarCore (sous KOrganizer et Merkuro) et Errands lisent chaque `RELATED-TO` comme le parent. DAVx⁵, le pont habituel sur Android, réécrit les types de la RFC 9253 en `PARENT` (pour OpenTasks et Tasks.org) ou les retire (pour jtx Board) quand il renvoie une tâche. Une attente sous la forme propre à la RFC 9253 peut donc devenir une sous-tâche, ou disparaître, dès qu’une autre application enregistre cette tâche. La forme propre à Sioul depuis le 27 octobre 2026 (`X-SIOUL-RELATED-TO`) est gardée telle quelle par DAVx⁵, et lue par aucune autre application ([Fonctionne avec](compatibility.md#other-apps-on-the-same-accounts)). Google ne sert aucune tâche en CalDAV.

??? info "Sources"
    Toutes lues le 8 octobre 2026, dans le dépôt, la documentation ou l’outil de suivi de chaque programme.

    - **RFC 9253**, « Support for iCalendar Relationships » (août 2022), §4, §5, §6.2, §8 : <https://www.rfc-editor.org/rfc/rfc9253.txt>
    - **RFC 5545**, §3.2.15 (`RELTYPE`) : <https://www.rfc-editor.org/rfc/rfc5545.txt>
    - **cfait**, sa spécification, `src/model/adapter.rs` et son journal des changements (0.1.7), et sa page F-Droid : <https://github.com/trougnouf/cfait>, <https://f-droid.org/packages/com.trougnouf.cfait/>
    - **Tasks.org**, sa documentation sur la synchronisation, `iCalendar.kt`, et les tickets 1202 et 2527 : <https://tasks.org/docs/sync/>, <https://github.com/tasks/tasks>, <https://github.com/tasks/tasks/issues/1202>, <https://github.com/tasks/tasks/issues/2527>
    - **Nextcloud Tasks**, `src/models/task.js`, et les tickets 131 et 3188 : <https://github.com/nextcloud/tasks>, <https://github.com/nextcloud/tasks/issues/131>, <https://github.com/nextcloud/tasks/issues/3188>
    - **jtx Board**, `Relatedto.kt` et son contrat : <https://github.com/TechbeeAT/jtxBoard>
    - **OpenTasks**, son contrat des tâches, et la FAQ de DAVx⁵ sur les tâches : <https://github.com/dmfs/opentasks>, <https://davx5.com/faq/tasks/advanced-task-features>
    - **DAVx⁵**, la correspondance des relations dans synctools (`RelationsBuilder.kt`, `RelationsHandler.kt`, `RelatedToHandler.kt`) : <https://github.com/bitfireAT/davx5-ose>
    - **Thunderbird**, `CalRelation.sys.mjs` et le bogue 194863 : <https://github.com/thunderbird/thunderbird-desktop>, <https://bugzilla.mozilla.org/show_bug.cgi?id=194863>
    - **KOrganizer, Merkuro et KCalendarCore**, `incidence.h`, `icalformat_p.cpp`, `incidencewrapper.cpp`, et le bogue KDE 37011 : <https://invent.kde.org/frameworks/kcalendarcore>, <https://github.com/KDE/korganizer>, <https://github.com/KDE/merkuro>, <https://bugs.kde.org/show_bug.cgi?id=37011>
    - **Errands**, `errands/lib/data.py` : <https://github.com/mrvladus/Errands>
    - **Vikunja**, ses pages sur les relations entre tâches et sur CalDAV, et `pkg/caldav/caldav.go` : <https://vikunja.io/help/task-relations/>, <https://vikunja.io/help/caldav/>, <https://github.com/go-vikunja/vikunja>
    - **Rappels d’Apple**, son guide d’utilisation : <https://support.apple.com/guide/reminders/welcome/mac>
    - **GNOME Evolution**, `e-cal-model.c` et le ticket 838 : <https://github.com/GNOME/evolution>, <https://gitlab.gnome.org/GNOME/evolution/-/issues/838>
    - **GNOME Endeavour**, ses sources et les tickets 347 et 488 : <https://gitlab.gnome.org/World/Endeavour>
    - **Planify**, `core/Objects/Item.vala` : <https://github.com/alainm23/planify>
    - **Chiri**, `src/lib/ical/vtodo.ts` : <https://github.com/chiriapp/chiri>
    - **2Do**, ses pages sur la synchronisation CalDAV et les liens entre tâches : <https://www.2doapp.com/docs/macos/sync-with-caldav>, <https://www.2doapp.com/docs/macos/task-links>
    - **Fantastical**, son aide : <https://flexibits.com/fantastical/help>
    - **todoman**, `todoman/model.py` et le ticket 568 : <https://github.com/pimutils/todoman>, <https://github.com/pimutils/todoman/issues/568>
    - **org-caldav**, `org-caldav.el` : <https://github.com/dengste/org-caldav>
    - **caldawarrior**, son README : <https://github.com/alexandrebarsacq/caldawarrior>
    - **tasknotes-caldav**, `src/caldav/vtodoRelations.ts` : <https://codeberg.org/schobernoise/tasknotes-caldav>
    - **Google Agenda**, son guide CalDAV (« Doesn’t support VTODO or VJOURNAL data ») : <https://developers.google.com/workspace/calendar/caldav/v2/guide>

### Comment le plan est fait {#how-the-plan-is-made}

- **L’ordre** : le tri topologique de Kahn sur les tâches ouvertes ; les boucles trouvées comme composantes fortement connexes (Tarjan 1972) et signalées, calmement. Les tâches liées par des attentes ou par le fait d’être des étapes d’une même tâche forment un courant (union-find) : **Pas maintenant** met de côté tout un courant pour la journée.
- **L’étape suivante**, parmi les tâches libres de commencer : celle qui est commencée ; puis celle dont le début au plus tard vient d’abord (sa date demandée, moins le travail qui attend derrière elle) ; puis votre ordre (`PRIORITY`) ; puis celle qui en libère le plus ; puis la plus petite.
- **Les jours** : chaque tâche va dans le premier jour qui a de la place dans les heures de son type, après ce qu’elle attend (et son délai) ; les événements, les repas, les siestes et la nuit sont retirés d’abord, avec cinq minutes autour de chaque événement et après chaque étape. Chaque jour est rempli à 85 % de ce qu’il tient, coût par coût et en tout ; la brume garde 60 % de la place d’aujourd’hui, le brouillard 30 %.
- **Les durées** : chaque tâche est placée avec sa durée corrigée ([Combien de temps prennent les choses](time.md#how-long-things-take)) ; chaque jour garde comme temps libre le 85e centile d’une simulation à graine de ses étapes (un effet commun à la journée, un par étape), au plus un tiers de la journée. La graine vient de la date et des tâches : chaque appareil dispose la même journée.
- **Ce que tient une journée** est rejoué à partir de vos journées à chaque fois, jamais gardé : le même historique donne le même plan sur chaque appareil. Ses règles, et quels nombres sont des suppositions : [les notes de conception (en anglais)](https://sioul.aurelienpierre.com/dev/capacity.html).
- Le plan est refait au démarrage, toutes les douze heures, à minuit, et aussitôt après tout changement dont il dépend, hors du fil de la fenêtre.

### La sécurité, précisément {#security-precisely}

- CalDAV seulement en HTTPS : une adresse `http://` est refusée. TLS par rustls, avec les certificats racines de votre système.
- Les mots de passe dans le trousseau du système : le Secret Service (KWallet, GNOME Keyring) sous Linux, le Trousseau d’accès sous macOS, le Gestionnaire d’identification sous Windows, le KeyStore d’Android.
- Google : OAuth 2.0 pour les applications natives (RFC 8252) avec PKCE (RFC 7636, S256), par une adresse de bouclage sur un port au hasard ; le jeton de rafraîchissement dans le trousseau, le jeton d’accès en mémoire seulement.
- Le partage entre vos appareils : chaque enregistrement scellé avec XChaCha20-Poly1305 (un nonce aléatoire de 24 octets chacun, lié à sa place), sous une clé tirée de votre phrase de passe par Argon2id (64 Mio, 3 passes) et gardée dans le trousseau de chaque appareil. La partie **Temps** porte le temps noté, la séance en cours, les revues du jour, la météo du jour et où vous en étiez ; **Listes gardées ici** porte les listes de tâches gardées sur cet appareil ([Le partage](sharing.md#what-it-protects-and-what-it-cannot-hide)).
- Les fichiers, sous Linux : les revues dans `~/.local/share/sioul/reviews/`, le temps dans `~/.local/share/sioul/time/`, en TOML lisible ; ailleurs, les dossiers de données du système.
- GitHub, par son extension : son API REST, en lecture seule, avec un jeton à portée limitée gardé dans l’entrée du trousseau de l’extension ; les tickets arrivent dans une liste que vous choisissez ; une tâche que vous y avez déjà avec le lien du ticket est marquée comme celle de l’extension plutôt que refaite.

### En ligne de commande {#from-the-command-line}

```
sioul tasks [now]                      the next step, why, and the one after it
sioul tasks list [--by project|list] [--done] [words]
sioul tasks board | timeline [--project <id>] | show <task>
sioul tasks add "Call the tax office tomorrow ~15m #taxes" [--list <account/id>] [--parent <task>] [--after <task>]
sioul tasks done | start | not-now <task>
sioul tasks weather clear|haze|fog
sioul tasks lists | new-list <account|local> <name> [--events]
sioul tasks import <file.toml> [--dry-run] [--no-sync]
sioul focus start <task> [--minutes 25] | status | stop [--done] [--note "…"]
```

Une tâche se nomme par son UID ou le début de son titre. `sioul tasks import` prend un plan écrit dans un fichier TOML, attentes avec délai comprises : [son format (en anglais)](https://sioul.aurelienpierre.com/dev/tasks.html#importing).
