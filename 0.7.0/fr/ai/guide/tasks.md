
# Les tâches {#tasks}

## En bref {#in-short}

Un plan écrit en liste est un mur : chaque ligne est là d’un coup, et l’étape suivante doit être retrouvée à chaque fois. Sioul fait du plan des tâches qui s’attendent les unes les autres, et montre la seule étape à faire maintenant, avec sa raison. Il dispose votre journée de lui-même, autour de vos événements, de vos repas et de votre repos, dans les heures que vous gardez pour chaque type de travail, et rien n’est jamais en retard. Vous dites comment est la journée, clair, brume ou brouillard, et une journée difficile en tient moins. Vos tâches sont des tâches standard sur votre propre serveur d’agenda, que votre téléphone et vos autres programmes voient.

<figure markdown="span">
  [![La page Tâches sur « Maintenant ». En haut, les onglets Maintenant, La journée, Routines, Liste, Tableau et Gantt, les réglages des Tâches à leur droite ; puis « Comment est aujourd’hui ? » avec Clair (choisi), Brume et Brouillard. Au milieu, quand reviennent les étapes qui demandent un bureau ouvert, et le temps que prennent les étapes d’ici la prochaine date, sur combien de place, puis une seule carte, « L’étape suivante » : « Esquisser deux mises en page pour l’accueil », « Fait partie de : Fougères : maquette de la page d’accueil · Médiathèque des Fougères — site web », pourquoi elle vient maintenant (« Deuxième étape de « Fougères : maquette de la page d’accueil ». », « Vous l’avez commencée. », qu’Envoyer la maquette à Iris l’attend et fait partie d’une tâche datée, « Elle libère deux autres étapes. »), « Environ 4 h » et là où vous en étiez, avec Commencer, Fait, Temporiser…, Détails et Qu’est-ce qui rend cela difficile ?. En dessous, « Ensuite » : « Envoyer la maquette à Iris », « Environ 30 minutes · Attend : Esquisser deux mises en page pour l’accueil » ; puis « Autres choix » et « Faites cette semaine », repliés ; en bas, à demi caché, Travail fini pour aujourd’hui.](../assets/screens/fr/tasks-now.png){ loading=lazy }](../assets/screens/fr/tasks-now.png "Ouvrir l’image en grand")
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

Cinq boutons : **Commencer**, **Fait**, **Temporiser…** (les mêmes quatre lignes que sur la fiche d’une tâche : **Pas maintenant**, **Pas aujourd’hui**, **Faire à…** et **Abandonner** ; voir [Une tâche, ouverte](#a-task-open)), **Détails** (les détails de la tâche, rien ne démarre) et **Qu’est-ce qui rend cela difficile ?**

Finir dit ce que cela a changé, une fois, dans la ligne d’état : « Fait. Cela libère : Envoyer la lettre recommandée. »

## Une nouvelle tâche {#a-new-task}

**Nouveau ▾ ▸ Une tâche** ouvre une nouvelle tâche à droite (sur un petit écran, elle prend la page), d’où que vous soyez : une ligne à taper, et rien d’autre à remplir. Sur un téléphone, **+** au bout de la ligne de la page ouvre le même menu. **Ajouter ▾ ▸ Une tâche** sur un message, un événement, une note, un contact ou un projet en fait une avec son titre et son lien déjà donnés.

- **Une ligne** : « Cirer les chaussures demain ~20m ». Ce que la ligne dit en plus du titre se lit pendant que vous tapez, comme pour [une étape en une ligne](#making-a-task-in-one-line) : un jour pour commencer, `~` combien de temps, `#` un projet ou une catégorie (ajoutés à ceux qu’elle a), `{…}` la date demandée. Chaque chose comprise s’affiche en étiquette avec ✕ : une touche dessus remet ses mots dans le titre, pour de bon. Un nombre reste dans le titre (« chapitre 2.3 », « commande #12345 »), tout comme un titre que Sioul donne (le sujet d’un courriel) : seul ce que vous tapez après se lit. Les mots que vous effacez emportent ce qu’ils avaient réglé, sauf si vous l’avez changé vous-même. Entrée crée la tâche.
- **Ses étiquettes sous la ligne**, déjà réglées : sa **liste** (absente quand vous n’avez qu’une liste), ce à quoi elle **sert** (travail, vos démarches, loisirs : voir [Heures](hours.md)), sa **catégorie**, pâle tant qu’elle n’en a pas ; puis combien de temps elle prend, sa date ou comment elle revient, et **+ Détail**. Chaque étiquette se change là où elle est, d’une touche, avant même que la tâche soit créée. La liste décide qui peut voir la tâche, puisqu’une liste peut être partagée avec des collègues ou la famille. Ce à quoi elle sert est réglé d’avance : vos heures choisissent, dans ce que permet la liste, et son menu le dit. Une liste de travail et de démarches, pendant vos heures de travail, donne le travail ; une liste personnelle le soir donne les loisirs. Choisir une autre liste le règle de nouveau, jusqu’à ce que vous choisissiez vous-même. Une tâche créée depuis un projet, ou avec des étiquettes, qui disent déjà à quoi elle sert n’est pas réglée par-dessus : elle les suit. Sans liste ni heures encore, rien n’est réglé.
- **+ Détail** garde tous les autres champs, un par ligne : ses étapes, ses notes, un projet, quelqu’un avec qui la faire, ce qu’elle attend, le temps d’y aller et de se préparer, ce qu’elle coûte et ce qu’elle apporte, un bureau ouvert et la facturation, son type, **Occupé pendant que j’y travaille**, les stocks qu’elle utilise. Une ligne choisie montre son champ sur la fiche, et seulement alors.
- Dans le ⚙ de Tâches, **Les nouvelles tâches vont dans** règle la liste où commence une nouvelle tâche (les nouvelles tâches des agents d’IA y vont aussi), et **Ce à quoi sert une nouvelle tâche** choisit entre *Selon les heures, dans ce que permet sa liste* et *Selon sa liste*, tout le domaine de la liste quelle que soit l’heure.
- La tâche est créée quand vous appuyez sur Entrée, ou quand vous quittez sa fiche avec quelque chose de tapé ; jamais par une touche sur une étiquette, si bien que sa liste se choisit jusque-là. Sioul qui passe à l’arrière-plan sur un téléphone garde la ligne telle quelle. Ensuite, chaque changement est gardé au fur et à mesure, comme pour toute tâche.
- La fermer garde ce que vous avez tapé : avec une ligne, la tâche est créée ; sans ligne, rien ne l’est. Une tâche créée par erreur se supprime comme une autre, avec **Annuler**.

**Nouvelle liste de tâches…**, dans ⚙ de Tâches (**Listes ▸ Gérer…** l’ouvre), fait une liste de tâches où vous choisissez : sur l’un de vos serveurs, ou sur cet appareil seulement. C’est le formulaire qui fait un agenda dans ⚙ d’Agenda ▸ **Vos agendas**, pour les tâches seules : son endroit, son nom, sa couleur, à qui il est et à quoi il sert. Sioul ne fait jamais de liste sur cet appareil de lui-même. Sans aucune liste encore, la page montre le même formulaire à sa place.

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
| tous les 14 jours, toutes les 2 semaines, tous les mois (ou en anglais : *every 14 days*, *every 2 weeks*…) | elle revient ce temps-là après la dernière fois qu’elle a été faite |
| chaque mardi, le 5 du mois (ou en anglais : *every tuesday*, *the 5th of the month*) | elle revient à ces dates, à partir de la prochaine |
| `@appel`, `@écrire`, `@enligne`, `@dehors`, `@lire`, `@réfléchir`, `@faire` | son type |

Ce que Sioul a compris s’affiche en petites pastilles avant que vous appuyiez sur Entrée. Un premier mot qui le dit clairement donne aussi le type : « Appeler… » est un appel. « Demander… » ne dit rien, car ce peut être un appel ou un message.

## Rien n’est en retard {#nothing-is-overdue}

- Un jour de début passé ne dit rien : la tâche est simplement libre.
- Une date demandée de l’extérieur se dit en temps restant : « Pour le 30 octobre : encore trois semaines ». Une fois passée : « Date demandée : le 2 octobre ». Jamais en rouge, jamais comptée.
- Le plan part toujours d’aujourd’hui. Un nouveau jour commence sans retard accumulé.

**Pas maintenant** et **Pas aujourd’hui** sont respectés sans discussion. **Pas maintenant** veut dire « pas encore » : tant qu’un rendez-vous ou un repas vous retient, l’étape attend sa fin (« Remise après Four, 09:15. ») ; sinon les autres étapes du jour passent d’abord, et elle revient avant tout ce qui est d’un autre jour. **Après…**, dans le même menu, laisse choisir le moment : la fin de quelque chose qui reste à venir aujourd’hui, ou une heure. En attendant, elle reste sous vos yeux dans **Plus tard aujourd’hui** sur Maintenant, avec **Reprendre maintenant** dans son menu, et sur la page de la journée ; **Annuler**, sur la barre d’état, la reprend. Elle garde son jour, jamais après sa date demandée. Sur une tâche avec des étapes, les deux agissent sur ses étapes ouvertes. **Pas aujourd’hui** la remet à demain, avec les étapes qui y sont liées (celles qui l’attendent, ou qui font partie de la même tâche), pour que l’étape suivante vienne d’autre chose. Sur une tâche qui revient chaque jour, **Pas aujourd’hui** saute plutôt ce tour : le suivant est demain de toute façon ([Une tâche qui revient](#a-task-that-comes-back)). Une tâche [non négociable](#not-negotiable) n’a pas de **Pas aujourd’hui**.

Rien ne compte ce que vous n’avez pas fait : ni série, ni score, ni nombre de reports. **Faites cette semaine**, replié sous Maintenant, montre ce qui a été fait, le tour d’une tâche qui revient compris.

## Comment est aujourd’hui ? {#how-is-today}

En haut de la page : **Clair**, **Brume** ou **Brouillard**. Il n’y a que vous pour le savoir ; rien n’est deviné d’après ce que vous faites.

- **Brume** garde moins pour aujourd’hui.
- **Brouillard** ne montre que les petites étapes. Une étape fait une journée complète.

La brume et le brouillard abaissent ce que tient la journée autant que sa place ([Ce que tient une journée](#what-a-day-holds)). Dire comment est aujourd’hui ne peut que rendre la journée plus légère, jamais plus pleine.

Un agent d’IA que vous connectez ne dit comment est aujourd’hui que si vous le lui demandez (`day_weather`), et le lit avec **Maintenant**.

Une tâche peut aussi dire **ce que ça coûte**, dans son panneau : *léger*, *comme d’habitude*, *lourd*, ou *ça recharge* (une marche, de la musique). Un jour clair prend deux tâches lourdes, un jour de brume une seule, un jour de brouillard aucune. Ce qui recharge ne prend pas de place dans le plan et n’est jamais imposé : après une étape lourde, cela vous est proposé. Dès qu’un de ses coûts est noté ([plus bas](#what-it-costs-and-what-it-gives-back)), le mot suit les notes au lieu d’être choisi.

## Commencer, et s’arrêter {#starting-and-stopping}

Commencer est le plus difficile, alors Sioul y aide. **Commencer** propose d’abord **Juste deux minutes**, puis 15, 25 ou 45 minutes, ou **Sans fin fixée**. Il est dans Maintenant, sur la carte d’une tâche, et dans le menu d’une tâche (un clic droit ou un appui long) dans **Liste**, **Tableau** et **Gantt**, pour n’importe quelle tâche, à toute heure. Une tâche qui a des étapes se commence par ses étapes, une à une.

La fenêtre de concentration reste au premier plan pendant que vous travaillez ailleurs (sur un téléphone, elle flotte par-dessus la page, dans son coin en bas à droite, et s’efface le temps d’écrire un message). Elle s’affiche dès que vous choisissez combien de temps ; si le minuteur ne peut pas démarrer, la fiche de la tâche dit pourquoi. Un disque se vide, d’une couleur neutre, sans tic-tac et sans son. Sous Linux et sur Android, une notification montre aussi le temps qui court, avec **Pause**, **Arrêter** et **Arrêter et terminer** ([Temps](time.md#where-time-comes-from)). Du temps passé loin du minuteur : **Commencer ▾ ▸ Noter du temps…**, de quand à quand, sur cette tâche. Démarrée, une tâche encore à faire passe parmi les commencées, par un préréglage des règles, **Une tâche commencée avec son minuteur** ([Règles](rules.md#presets)), sans bruit, son **Annuler** sur la fiche de la règle.

Sur la fiche d’une tâche, **Commencer** montre lui-même son minuteur pendant qu’il tourne : *En cours · 12 min*, ou *En pause · 12 min* (le temps seul là où la largeur d’un téléphone manque), et suit aussitôt un appui sur la notification ou sur un autre appareil. Pressé alors, il arrête le minuteur, comme le fait **Arrêter** dans la notification, ce que dit la ligne d’état avec **Annuler** ; puis une ligne, **Ce qui a été fait cette fois…**, attend en haut de la fiche si vous voulez le dire : Entrée la garde à côté de ce moment, sous **Ce qui a été fait**, et rien de tapé ne garde rien. Pendant que tourne le minuteur d’une autre tâche, **Commencer** reste tel quel, et commence celle-ci.

- Pendant qu’elle tourne : **Pause** (**Reprendre** une fois en pause), **Cinq minutes de plus** quand la séance a une fin, et **Arrêter**.
- Sioul mis à jour, ou l’appareil redémarré, pendant qu’il tourne : le minuteur continue, son temps compté, et sur un téléphone sa notification revient sans ouvrir Sioul.
- Deux minutes avant la fin : « Encore deux minutes : le moment de trouver où s’arrêter. »
- À la fin : **Continuer**, ou **S’arrêter ici, cela compte**.
- S’arrêter propose deux lignes, chacune facultative : **Ce qui a été fait cette fois…**, gardée à côté de ce moment sur la fiche de la tâche (**Ce qui a été fait**), et **La prochaine fois, commencer par…**, montrée quand la tâche revient.
- **Occupé pendant que j’y travaille**, sur le panneau de la tâche : tant que son minuteur tourne vous êtes indisponible, et avec **Pendant une indisponibilité** coché « Ne pas déranger » tient sur tous vos appareils ; son temps compte dans la disponibilité que vous partagez ([Occupé](notifications.md#busy)). Désactivé sauf si vous le mettez. Sur une tâche avec des étapes, le minuteur d’une étape vous rend indisponible aussi. Sous l’interrupteur, une ligne dit ce que la disponibilité que vous partagez contient pour la tâche, ou que son temps n’est pas encore connu.

Le temps est noté pour la tâche, et pour son projet : pour le facturer, et pour apprendre combien de temps les choses prennent vraiment ([Temps](time.md)). Le temps passé sur les étapes d’une tâche compte aussi pour la tâche : une fois qu’elle est faite, il est tout entier comparé à la première estimation de la tâche ([Comment le plan apprend](time.md#how-the-plan-learns-from-your-time)). Un minuteur oublié est coupé quand vous l’arrêtez, et le moment le dit ([Temps](time.md#where-time-comes-from)). Toutes les 45 minutes, sauf si vous le changez dans [Santé](health.md#moving), une pause pour bouger est proposée : **Faire la pause**, avec une ligne sur où vous en êtes, ou **Pas maintenant** ; manquée, la séance continue de compter.

**Où vous en étiez.** Chaque fois que quelque chose vous interrompt (une pause, un repas, la nuit, la fin de la journée, un minuteur arrêté), vous pouvez laisser une ligne sur où vous en étiez ; **Où j’en suis…**, dans la fiche qui s’ouvre depuis les mots de maintenant au début de la barre, en laisse une à tout moment. Elle revient en haut du Porche et de la page Tâches, et dans la fenêtre de concentration, jusqu’à ce que vous appuyiez sur **C’est fait**. Quand vous [partagez entre vos appareils](sharing.md), vos autres appareils la montrent aussi.

### En fond {#in-the-background}

Certaines tâches continuent sans vos mains et restent dans votre tête : un programme qui se construit, une machine à laver, un four, une réponse que vous attendez. Mettez une telle tâche **En fond**, et prenez-en une autre en main pendant ce temps.

- **En fond** se trouve à côté de **Pause** et **Arrêter**, sur le minuteur seulement : la fenêtre de concentration et, sous Linux et sur Android, la notification. Aucune fiche de tâche ne gagne de bouton.
- Il demande quand vous voulez y revenir : **Revenir dans 15 min**, **Revenir dans 30 min**, une heure que vous tapez (10:45), ou **Quand je veux**. Une ligne, si vous le souhaitez, dit où vous en êtes.
- La tâche en main s’arrête là, et ses minutes sont gardées, comme **Arrêter** les garde.
- Sous la tâche en main, le minuteur montre une ligne par tâche en fond : « En fond : la construction, retour dans 11 min ». Touchez une ligne pour reprendre sa tâche en main. Sur un téléphone, la même notification porte les lignes, jamais une deuxième ; sans rien en main, son bouton est **Y retourner**.
- À l’heure choisie, Sioul le dit une fois : « La construction : 15 min sont passées. », avec **Y retourner** et **Encore 10 min**. « Ne pas déranger » et les pauses décident toujours quand cela peut sonner : cela attend alors, et c’est dit une fois qu’ils finissent. Avec **Quand je veux**, rien n’est dit.
- Un agent d’IA, ou un programme par la ligne de commande, peut dire qu’une tâche que vous avez mise en fond a besoin de vous : « Sioul a besoin de vous : 2 décisions à prendre ». Ces mots s’affichent sur sa ligne, en texte simple sur une ligne, et sont dits une fois. Seule une tâche que vous avez mise en fond peut vous demander.
- Vous avez démarré une deuxième tâche sans appuyer sur **En fond** ? La première s’arrête, comme avant, et le minuteur propose **La garder en fond** pendant quelques minutes. Sioul ne devine pas que vous allez y revenir.
- **Que faire en attendant ?**, sous les lignes, montre jusqu’à trois tâches seulement quand vous le touchez : libres maintenant, assez courtes pour être faites en entier dans le temps qui reste, et légères pour la tête (réflexion à 3 ou moins, ou marquées légères). Une tâche qui ne dit ni sa durée ni son poids n’est jamais proposée.
- Une tâche faite ou abandonnée pendant qu’elle est en fond en sort d’elle-même.

Les minutes appartiennent à la tâche en main. Le temps en fond est gardé à part, jamais facturé et jamais ajouté aux minutes de la tâche : la page Temps et les agents le lisent à côté du reste ([Temps](time.md#where-time-comes-from)). Dans la charge de la journée, une tâche en fond garde son coût de réflexion, d’émotions et d’inquiétude, puisqu’elle reste dans votre tête ; son coût pour le corps s’arrête ([Ce que tient une journée](#what-a-day-holds)). L’indisponibilité, les pauses pour bouger et « Ne pas déranger » pendant la concentration suivent la seule tâche en main.

Le rappel est une règle propre à Sioul, **Une tâche en fond vous rappelle**, dans le tableau des Règles : désactivez-la là, ou faites vos propres règles sur ce que fait une tâche en fond ([Règles](rules.md)).

Vos autres appareils voient les mêmes tâches en fond dès que chacun fait tourner un Sioul qui les connaît ; d’ici là chaque appareil garde les siennes.

### Qu’est-ce qui rend cela difficile ? {#what-makes-it-hard}

Cinq réponses : *Je ne sais pas par où commencer*, *C’est trop gros*, *Cela me pèse*, *C’est ennuyeux*, *Pas d’énergie aujourd’hui*. Chacune apporte une aide : les détails de la tâche ouverts, avec ses notes et ses courriels ; une étape ajoutée ; deux minutes proposées (**Juste deux minutes**, sous la carte : le temps ne démarre que si vous appuyez) ; ou une journée plus légère. Seul **Commencer** fait démarrer le temps.

## La journée {#the-day}

**La journée** est une page où l’on écrit. En haut, une seule liste par heure : les rendez-vous du jour, et ses tâches à l’heure où la journée les pose, puis les tâches que les heures ne tiennent pas, marquées « – ». Le rond d’une tâche la coche : un appui la marque faite sans l’ouvrir ; un appui sur la ligne ouvre sa fiche, un appui long (un clic droit) propose **Fait**, **Pas maintenant** et **Pas aujourd’hui**. Une tâche demandée pour aujourd’hui montre son losange et « avant 19:00 », avec ses minutes ; une tâche remise dit « plus tard aujourd’hui ». Une ligne que vous écrivez et qui commence par une heure, « 15:00 appeler la banque », se place parmi elles à cette heure, gardée telle que vous l’avez écrite. Un jour où une tâche est demandée pour une heure d’aujourd’hui, une ligne en haut dit si cela tient : « D’ici 18:15 : environ 1 h 35 d’étapes, 2 h 40 de place. » Aujourd’hui s’ouvre à l’heure qu’il est ; ce qui est passé est au-dessus. En dessous, ce que vous écrivez : de courtes lignes, gardées exactement telles que tapées. Rien n’invite à écrire, ne pose de question ni ne compte quoi que ce soit. **Maintenant** y mène (« Toute la journée »). Sur une fenêtre large, l’horloge montre les heures à côté de la page.

- **Écrire une ligne** : tapez dans le champ en bas et appuyez sur Entrée. Une ligne reste une ligne. Dès que des mots sont tapés, deux boutons disent d’avance ce qu’ils en feraient, « Tâche jeudi », « Rendez-vous jeudi, 14:00 », et le font quand vous appuyez sur l’un d’eux ; la ligne de la page est alors liée à ce qu’il a fait. Dans le ⚙ de Tâches, **Entrée sur la page de la journée** peut faire écrire une tâche à Entrée.
- **Une ligne touchée** ouvre son menu : en faire une tâche ou un rendez-vous, la barrer, la modifier, la retirer. Une ligne liée à une tâche ou à un rendez-vous ouvre sa fiche ; son cercle se remplit une fois la tâche faite. Chaque changement a son **Annuler**.
- **Les jours précédents** viennent au-dessus, en remontant. Seuls les jours où vous avez écrit y sont : un jour sans rien d’écrit n’a pas de page et ne montre rien. Toucher une ligne d’un jour précédent propose aussi **Reprendre aujourd’hui**, qui l’écrit de nouveau sur la page d’aujourd’hui et laisse l’ancienne.
- **Un autre jour** : ◂ et ▸ à côté de la date, ou ⋮ **Aller à un jour…** ; **Aujourd’hui** vous ramène. Le champ dit alors pour quel jour il écrit.
- **De partout** : **Nouveau ▸ Une note ▸ Une ligne sur la journée** ouvre la page d’aujourd’hui, son champ prêt.
- **À minuit, rien ne bouge.** Une ligne reste sur son jour. Une tâche revient par le plan, le jour qu’il choisit. Rien ne marque ce qui n’a pas été fait.

Chaque jour écrit est un fichier Markdown de votre dossier de notes, `2026-12-23.md`, le nom que d’autres programmes de notes donnent à une note du jour. La première ligne que vous écrivez demande une seule fois où les garder, en proposant « Journées », ou le dossier qu’utilisent déjà vos notes du jour. Le fichier ne contient que ce que vous avez écrit ; les rendez-vous et les tâches sont relus autour, jamais copiés. Deux appareils qui ont écrit sur la même journée chacun de leur côté gardent toutes les lignes : Sioul les réunit à la lecture suivante, et une copie laissée par un conflit ne s’en va qu’une fois tout ce qu’elle contenait sur la page.

### Les heures {#the-hours}

L’horloge en haut à droite montre les heures à la place de la page, et inversement ; Sioul garde votre choix sur chaque appareil. Les heures sont le Jour de l’[Agenda](agenda.md#day-and-week) : tout ce qui a une heure s’y affiche, et ses cartes, ses glissements et son « + » marchent comme dans l’Agenda. Elles disposent la journée heure par heure : vos heures selon ce à quoi elles servent (travail, vos démarches, loisirs), les événements à leur heure, vos repas et vos siestes ([Santé](health.md#meals-rest-and-sleep)), et les étapes que le plan donne aujourd’hui dans les heures prévues pour elles, à partir de maintenant, avec une pause entre elles. Une tâche à rendre ou qui commence aujourd’hui que le plan n’a pas pu placer s’affiche quand même, discrètement, à son heure ou avec la journée. Les heures montrent les étapes de chaque domaine, quelle que soit l’heure ; le bouton à côté d’**Agendas** (« Tous les domaines ▾ ») garde celles des domaines que vous cochez ([Quelles étapes](agenda.md#day-and-week)). Le temps gardé avant et après une tâche ou un événement s’affiche à part, « Autour : … ». Une ligne montre l’heure qu’il est ; l’étape en cours est mise en évidence, la suivante entourée d’un trait. Ce que vous avez fini ou abandonné n’est pas dessiné, pour que la journée reste lisible : **Faites cette semaine**, replié sous Maintenant, le liste, et Chercher le trouve avec **Faites**.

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

Ils sont à vous, à remplir ou à laisser vides, et calmes : les messages des sites et les pauses pour bouger attendent qu’ils finissent. Les médicaments, les repas, les codes demandés, les appels et l’alarme d’un événement passent toujours. Une fois que vous avez dit que certaines choses vous rechargeaient bien ([Comment ça s’est passé ?](#how-was-it)), l’une d’elles peut être proposée, une autre chaque jour. **Du temps pour vous** se désactive dans le ⚙ des tâches.

Après la dernière étape, un peu de temps est gardé libre, si des étapes prennent plus longtemps ([Combien de temps prennent les choses](time.md#how-long-things-take)). Comme les créneaux de temps pour vous, il garde sa place dans la journée sans mots écrits dessus ; laissez le pointeur dessus pour les lire, et un lecteur d’écran les dit. Quand quelque chose a changé ce que tient aujourd’hui, une ligne au-dessus de la journée dit pourquoi, en mots.

<figure markdown="span">
  [![La journée : les onglets Maintenant, La journée (choisi), Routines, Liste, Tableau et Gantt, les réglages des Tâches à leur droite ; puis ‹ et › autour de « Aujourd’hui » et sa date, l’horloge et ⋮ ; puis une seule liste par heure, l’heure de chaque ligne à gauche et sa durée ou sa fin à droite : 09:00 Sam, jusqu’à 12:00, un rendez-vous marqué d’une barre ; 09:05 « Remercier Oscar pour les photos », 15 min, son rond plein et ses mots barrés ; 10:15 Fougères : revue de la page d’accueil, jusqu’à 11:15, un autre rendez-vous ; 14:05 Esquisser deux mises en page pour l’accueil, 120 min ; 16:45 Rédiger un devis pour la Coopérative des Champs Verts, 15 min ; puis, marquée « – », Passeport : prendre rendez-vous à la mairie, 15 min ; en bas, le champ vide « Une ligne ».](../assets/screens/fr/tasks-day.png){ loading=lazy }](../assets/screens/fr/tasks-day.png "Ouvrir l’image en grand")
  <figcaption>La journée : une seule liste par heure, et le champ pour écrire une ligne.</figcaption>
</figure>

## Liste, Tableau, Gantt {#list-board-timeline}

À un onglet de Maintenant :

- **Liste** : toutes les tâches ouvertes dans l’ordre du plan, groupées **Par projet** ou **Par liste** ; ou l’une après l’autre **Par date demandée** (sous **Date passée**, **À venir**, puis **Sans date**), **Par création** ou **Par modification**, la plus récente d’abord, avec **Ordre inverse** pour ces trois-là. Les facultatives viennent en dernier. Une tâche avec des étapes est une ligne : « Aller chez le médecin · jeu. 29 oct. 14:00 · ensuite : Se brosser les dents » (l’heure de son rendez-vous, quand elle en prépare un, puis son étape suivante) ; sa flèche ▸ montre ses étapes dessous, dans leur ordre, et ▾ les replie. Sioul se souvient de celles que vous avez ouvertes ; une recherche montre toutes les étapes.
- **Tableau** : *Libres de commencer*, *Commencées*, *En attente*, *Faites* (les deux dernières semaines). Une tâche qui a des étapes tient sur une carte, là où en est son étape la plus avancée, jusqu’à ce que sa flèche montre ses étapes. Les cartes se déplacent par glisser-déposer, à la souris ou au pavé tactile ; sur un écran tactile, glisser fait défiler le tableau. Sur un téléphone, les colonnes se suivent l’une sous l’autre. « En attente » est décidé par ce que chaque tâche attend, et chaque carte dit quoi. Au-delà de trois tâches commencées, une ligne demande : « En finir ou en garer une ? »
- **Gantt** (elle s’appelait Calendrier) : chaque tâche ouverte sur ses jours, la date demandée en petit losange, les jours sans place grisés. Une tâche qui a des étapes tient sur une barre, sur les jours de ses étapes, jusqu’à ce que sa flèche les montre. Un projet, ou tous. Le bouton **Gantt** d’un projet ouvre cette vue, limitée au projet.

<figure markdown="span">
  [![La Liste : les onglets Maintenant, La journée, Routines, Liste (choisi), Tableau et Gantt, avec ⋮ ; puis Chercher et Filtres. Les tâches groupées par projet, chacune avec son rond à cocher, l’icône de sa catégorie et un point de couleur à droite : Médiathèque des Fougères — site web, sa tâche plus grosse « Fougères : maquette de la page d’accueil » repliée sur une ligne avec › et « prochaine étape : Esquisser deux mises en page pour l’accueil » dessous, puis « Facturer la médiathèque pour l’étape maquette » (sa date et les jours qui restent, « Environ 15 minutes · Attend : Envoyer la maquette à Iris ») et « Fougères : page des horaires » ; Impôt sur le revenu 2026, trois tâches, « Lire l’avis d’impôt 2026 » (« encore deux semaines · Environ 20 minutes ») d’abord ; puis Sans projet, à partir de « Réserver la salle d’escalade pour samedi » (« encore trois jours · Environ 5 minutes »).](../assets/screens/fr/tasks-list.png){ loading=lazy }](../assets/screens/fr/tasks-list.png "Ouvrir l’image en grand")
  <figcaption>La liste, par projet.</figcaption>
</figure>

Sur **Liste**, **Tableau** et **Gantt**, une ligne sous les onglets cherche et filtre, les mêmes choix pour les trois : **Chercher** (des mots du titre, des notes ou des catégories) ; l’état (**À faire** et **Commencée**, sauf si vous cochez **Faite** ou **Abandonnée** ; le Tableau et le Gantt ne montrent que les états cochés dès que vous les changez) ; le domaine ; la catégorie, plusieurs à la fois, ou **Sans catégorie** ; le projet, ou **Sans projet** ; les listes ; à qui les tâches sont confiées (**Moi**, sauf si vous choisissez, ou **Personne**, [Les tâches confiées à d’autres](#tasks-given-to-others)) ; puis **Plus de critères…** : le type, avec une date demandée ou non, entre deux jours. Chacun dit sa valeur une fois réglé, et **Tout montrer** remet tout. Les tâches faites et abandonnées sont celles des deux dernières semaines, et toutes dès que vous cherchez ou donnez des jours. **Maintenant** et **La journée** n’en suivent rien. Le plan reste entier : un appel qui attend un message attend toujours. Sioul garde vos choix sur chaque appareil, sauf les mots et les jours. Sur un téléphone, ils se replient derrière un bouton, **Filtres**, qui dit combien sont réglés : « Filtres (2) ».

La liste des catégories ne propose que celles des tâches affichées : celles du projet choisi, sur les listes cochées. Une liste que quelqu’un partage avec vous, décochée, garde ses catégories hors de la liste, pour qu’elles ne se mêlent pas aux vôtres ; cochée de nouveau, elles reviennent. Quand une catégorie choisie n’est plus sur aucune tâche affichée, elle est retirée du filtre et Sioul le dit une fois. La fiche d’une tâche et la barre qui change plusieurs tâches proposent toujours toutes les catégories.

**Vos heures ne façonnent que Maintenant.** La journée, Liste, Tableau et Gantt montrent chaque tâche, travail, administratif et loisirs, quelle que soit l’heure : une tâche de travail y est aussi le soir, et La journée montre les étapes du jour de toutes. Maintenant reste calme et montre ce à quoi l’heure sert.

**Listes**, parmi eux, est le filtre de l’agenda lui-même, ses listes de tâches ici ([Agenda](agenda.md#several-agendas)). Sur Maintenant, une liste qu’il laisse de côté, une liste de travail le soir ou une que vous avez décochée, garde ses tâches hors de vue, le plan entier. Sur Liste, Tableau et Gantt, seul ce que vous avez dit laisse une liste de côté, comme sur Jour, Semaine et Mois de l’Agenda : une que vous y avez décochée ou gardez cachée, ou toute liste hors d’un ensemble que vous avez choisi ; les heures, jamais. Ce que vous cochez tient jusqu’à ce que vos heures de travail changent. Une liste que vous lisez seulement reste telle qu’elle est : ses tâches s’ouvrent pour être lues.

## Chercher, et changer plusieurs à la fois {#search}

**Liste**, le dernier onglet de l’Agenda, liste chaque événement à toute heure, et la liste des tâches chaque tâche : chacune cherche et filtre d’elle-même ([plus haut](#list-board-timeline), et [l’Agenda](agenda.md)). Les mots sont trouvés dans le titre, les notes ou le lieu, chaque mot quelque part, sans tenir compte des accents ni des majuscules. Ce qui vient est listé d’abord, le plus proche en premier, puis le passé, le plus récent en premier, puis ce qui n’a pas de date. Un appui ouvre sa fiche.

**Agendas** restreint les deux listes aux agendas qu’il coche. Quand il laisse de côté ce que la liste de l’Agenda aurait montré, une ligne sous la liste le dit (« Deux résultats dans des agendas non cochés. »), et **Les afficher tous** les montre tant que vous restez sur la liste ; **Revenir aux agendas cochés** y revient.

**Changer plusieurs à la fois**, dans la liste des tâches et dans la liste de l’Agenda : **Sélectionner**, dans leur **⋮**, met une case sur chaque ligne ; un clic ou un appui sur une ligne la choisit ou la laisse alors. La barre prend la place de la recherche et des filtres, pour que rien ne bouge, et dit combien ; **×** y laisse tout. En raccourci, **Ctrl** avec un clic choisit une ligne, **Maj** avec un clic chaque ligne depuis la dernière choisie, et sur un écran tactile un appui long choisit ; chacun allume **Sélectionner**. La barre les change tous d’un seul geste : **Projet**, **Type**, **Catégorie**, **Jour…** (la date demandée d’une tâche, son heure gardée ; un événement déplacé à ce jour, à son heure), **État**, **Liste ou agenda**, **Faites**, **Supprimer**. **Annuler** sur la ligne d’état remet tout comme avant ; une suppression attend dix secondes, comme une seule. Ce qu’un changement groupé laisse tel quel est dit, chacun avec pourquoi : une réunion avec d’autres (changez-la depuis sa fiche, qui prévient ses invités), un agenda ou une liste que vous lisez seulement, un événement qui se répète déplacé à un autre jour (depuis sa fiche), une liste qui ne garderait pas tout d’une tâche.

## Une tâche, ouverte {#a-task-open}

Une tâche s’ouvre dans sa carte à droite, à côté de la liste (sur un petit écran, elle prend la page), depuis n’importe quelle vue et depuis l’[agenda](agenda.md) : un clic dessus, **Détails** dans son menu (clic droit, ou appui long sur un écran tactile), ou **Détails** sur la carte de Maintenant. Rien ne démarre sans vous.

**La largeur de la fiche est à vous**, sur un ordinateur : faites glisser son bord gauche, là où une courte poignée s’affiche. Au clavier, appuyez sur Tab jusqu’à ce que le bord soit entouré, puis ← élargit la fiche et → la rétrécit, quatre fois plus avec Maj ; aucune touche de lettre n’y fait rien. Un double appui sur le bord, ou Entrée, redonne à la fiche sa propre largeur. La largeur est gardée sur cet appareil, une pour chaque taille de fenêtre, entre la largeur d’un téléphone et une bande de la page gardée en vue. Chaque fiche s’ouvre à cette largeur, celle d’une tâche comme celle d’un rendez-vous, depuis Tâches, l’Agenda, Projets, Chercher ou les liens d’un message. Si large que soit la fiche, ses notes gardent une ligne d’environ 75 caractères, qui se lit bien. Sur un téléphone, la fiche prend toute la page, comme avant.

La fiche montre ce que la tâche a, jamais les champs qu’elle pourrait avoir. Trois parties restent en place pendant que le reste défile :

- **En haut** : **‹ Tâches**, qui revient en arrière (à la fiche d’où vous venez, quand vous l’avez ouverte depuis une autre), puis **Commencer**, **Fait** et **Temporiser…**, chacun avec ses mots, sur un téléphone aussi. **Temporiser…** ouvre quatre lignes, chacune disant ce qu’elle fait : **Pas maintenant** (plus tard aujourd’hui), **Pas aujourd’hui** (revient demain ; absent quand la tâche est [non négociable](#not-negotiable)), **Faire à…** (choisir l’heure : [fixée à une heure](#pinned-to-a-time)) et, à part, **Abandonner** (gardée barrée, hors du plan ; **Rouvrir** la ramène). Abandonner se dit dans la ligne d’état, avec **Annuler**, qui remet aussi ses créneaux ; sur une tâche qui revient, ses mots disent qu’elle ne reviendra plus ; sur une tâche avec des étapes, ses étapes ouvertes sont abandonnées avec elle, et la ligne dit combien. Une tâche avec des étapes n’a ni **Commencer** ni **Fait** : ses étapes se commencent et se font une à une. Une tâche faite ou abandonnée a **Rouvrir**.
- **Son titre**, toujours en vue : entier quand la fiche est en haut, sur deux lignes au plus une fois qu’elle défile, pour que ce qu’est la tâche reste sous vos yeux au bout d’une longue description. Le temps passé suit son dernier mot, en gris : « 12 min passées » ; sur une tâche qui revient, le tour du jour seulement (« 8 min aujourd’hui »). Il se cache dès que la fiche défile, et rien ne s’affiche quand aucun temps n’a été passé. Une touche sur le titre l’écrit sur place.
- **En bas**, la barre des liens : **Ajouter** crée quelque chose de nouveau lié à elle, de chaque type que vous faites dans Sioul (**Un événement** aussi long que son estimation, **Une note**, **Un courriel**, qui commence un brouillon aux personnes qu’elle concerne, **Du temps passé sur cette tâche**, un papier, un paiement… : [Créer quelque chose à partir d’une chose](ties.md#add)) ; **Lier à…** lie autre chose ; **Liens**, avec leur nombre, montre toute la chaîne, ce à quoi ces choses sont liées aussi ([Liens](ties.md)) ; **Supprimer**, à part, avec **Annuler**. Sur un téléphone ce sont des icônes seules, leurs mots dits par un lecteur d’écran et montrés par un appui long ; sur un ordinateur, chaque icône a son mot. La même barre termine chaque fiche : celle d’un rendez-vous, d’une note, d’un contact, d’un projet, d’un courriel, d’une personne, d’un budget, d’un paiement. Là où quelque chose ne peut pas être supprimé, **Supprimer** garde sa place, grisé, et un appui dit pourquoi.

Entre elles, dans une seule zone qui défile :

- **Ses étiquettes**, toujours dans le même ordre : ce qui classe la tâche d’abord, sa **liste** (absente quand vous n’avez qu’une liste), ce à quoi elle **sert** (sa marque montre les domaines dits : trois parts, le travail, les démarches et les loisirs, chacune dans sa couleur, et le ménage au centre ; le mot de l’étiquette les dit aussi), **Corvée** ou **Soin de soi** (« Corvée ou soin de soi » en pâle tant que vous ne l’avez pas dit ; **Ne pas le dire** le retire ; pour une tâche qui revient, cela se dit pour le tour du jour seulement), et sa **catégorie** (« Catégorie » en pâle tant qu’elle n’en a pas : tapée, ou choisie parmi celles en usage, comme pour les contacts et les courriels ; une tâche qui en a plusieurs les montre chacune, une touche change celle-là, et **Sans catégorie** les retire toutes, avec **Annuler**) ; puis son temps : combien de temps elle prend (des durées seulement, ou **Autre durée…**, qui garde aussi une version longue : l’étiquette dit alors « Courte, 20 min » ou « Longue, 45 min », celle du jour, et son menu choisit ; le soin de soi prend la longue sauf si vous choisissez), sa date demandée ou comment elle revient, et **+**, qui ajoute un détail. Une touche sur une étiquette la change là où elle est. L’étiquette de la date garde la date demandée et son heure ([Une date demandée et son heure](#a-date-asked-and-its-hour)), le jour où elle peut commencer, comment elle revient et, pour une tâche qui revient, ce qu’un jour chargé fait de son tour (**Il attend un jour avec de la place**, ou **Ce tour est sauté**), et **Non négociable** ;
- le rendez-vous qu’elle prépare, avec dessous l’heure de partir (« Partir à 13:10 · Bus 24 »), et son heure quand elle est fixée ;
- **sa description**, avec sa liste à cocher : une touche sur une case la coche, et la fiche reste où elle est. **Modifier les notes** dessous, une double touche sur les mots, F2 ou Entrée sur eux, ou **+ ▸ Notes**, les écrit sur place, telles qu’elles sont, en Markdown, avec **Ajouter une liste à cocher** et **Revenir à la lecture** dessous ; Ctrl+Entrée ou Échap revient aussi à la lecture, enregistré, le clavier sur **Modifier les notes**. Ce que vous avez tapé est gardé quand vous le quittez, avec **Annuler**, et la tâche telle qu’elle était va parmi les versions précédentes de cet appareil (Paramètres ▸ Partage ▸ Voir les versions précédentes), à remettre plus tard ; un champ vide ne remplace jamais des notes, sauf si vous les avez vidées vous-même. Quand les notes ont changé entre-temps sur un autre appareil, leurs coches sont gardées sur ce que vous avez tapé, et tout autre changement est dit, son **Annuler** ramenant l’autre version. Fermer la fenêtre ou quitter garde ce que vous tapiez ;
- ce qu’elle dit d’elle-même : ce qu’elle attend et ce qu’elle libère, où vous vous êtes arrêté, quand elle a été faite ;
- les détails qu’elle a, chacun changé là où il est : **ses étapes** dans leur ordre (chacune se coche ici ; à la souris, glissez une étape à une autre place ; son menu, clic droit ou appui long, propose **Monter**, **Descendre**, **Découper cette étape**, **En faire une tâche à part** et **La ranger dans la liste** ; au clavier, Alt+↑ et Alt+↓), **ce qu’elle attend**, chaque attente avec son délai (« deux semaines après elle », et **Puis attendre** pour la suivante ajoutée), les personnes sous **Assigné à**, son **Projet**, le temps **Avant** et **Après** (pour se préparer, y aller et revenir : gardé libre autour d’elle dans votre plan, jamais compté comme une pause), ce qu’elle coûte et ce qu’elle apporte ([plus bas](#what-it-costs-and-what-it-gives-back)), **Où et quand** (son lieu, avec son adresse et **Itinéraire**, comme pour un événement ([Agenda](agenda.md#status-map-directions)), **Seulement quand c’est ouvert** avec les horaires de son bureau, **De jour** et **Par temps sec** : [plus bas](#offices-have-hours)), **Facturé** ([Temps](time.md)), son **Type**, **Occupé pendant que j’y travaille** ([plus haut](#starting-and-stopping)), ses stocks. Un détail qu’elle n’a pas est une ligne de **+**, et ne se montre qu’une fois choisi ;
- **ses trois premiers liens** : le courriel d’où elle vient, ses notes, les personnes, les brouillons, le projet, chacun s’ouvrant là où il vit, puis « et 2 autres », qui ouvre toute la chaîne.

Une autre **Liste** déplace la tâche ; quand cette liste ne garderait pas tout (Google Tasks garde moins), Sioul dit quoi, et demande d’abord.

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

- **Cochez-la là où vous la lisez** : dans les détails de la tâche, ou sous **Plus** pour un événement, un appui sur une case, ou n’importe où sur les mots de sa ligne, la coche, un autre la décoche ; un lien dans la ligne s’ouvre toujours. Son menu (clic droit, ou appui long sur un écran tactile) propose aussi **Pas besoin cette fois**, qui n’est ni fait ni manqué.
- **La case d’une tâche montre sa coche tout de suite**, dans sa fiche et dans **À emporter** d’un rendez-vous : la coche s’écrit en arrière-plan, à son tour avec les autres changements de la tâche, et la ligne d’état le dit avec **Annuler**. Seules les fiches qui montrent la tâche la relisent ; les listes, le plan et l’agenda restent tels quels, puisqu’une coche ne change aucun d’eux. Quand la coche ne peut pas s’écrire (la liste a changé entre-temps, une liste que vous lisez seulement), la case revient comme avant, et la fiche dit pourquoi, avec **Réessayer** et **Laisser**.
- **Rien ne la compte.** Un élément n’est pas une tâche : il n’est jamais planifié, jamais en retard, jamais demandé. Pour faire de quelque chose une étape à part, ajoutez une étape.
- **Les autres programmes montrent la liste telle qu’elle est écrite**, une ligne chacun, « - [ ] Carte Vitale » ; vous pouvez y cocher un élément en tapant un x entre les crochets.
- **Cochée sur deux appareils à la fois**, chaque changement est gardé : deux appareils qui cochent, décochent ou reformulent des éléments différents n’en perdent aucun, et une case décochée sur l’un reste décochée. Quand les deux ont changé le même élément, le changement le plus récent l’emporte, et l’autre version va parmi les versions précédentes.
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

Une tâche marquée **Seulement quand c’est ouvert**, sous **Où et quand** sur sa fiche, n’est proposée que pendant l’ouverture de son bureau, et n’est prévue que ses jours-là, jamais un jour férié que Sioul connaît. Un samedi, l’étape suivante est une étape que vous pouvez faire. Les horaires de son bureau sont, du plus précis au plus général : ceux saisis sur la tâche, avec une pause de midi ; sinon ceux de la fiche du premier bureau qu’elle concerne qui en a, ceux du téléphone pour un appel ([Horaires d’ouverture](contacts.md#opening-hours)) ; sinon les horaires habituels des bureaux (du lundi au vendredi, de 09:00 à 17:00, sauf si vous les changez dans le ⚙ de la page Tâches). Son panneau dit lesquels elle suit et de qui, avec ce qui est vrai maintenant (« Centre des impôts : ouvert jusqu’à 12:00 »), ses horaires jour par jour, **Sa fiche** et **Appeler**. Une tâche que vous reliez à une fiche qui a des horaires (son lieu, ou l’organisme auquel un appel ou une sortie est relié) est cochée **Seulement quand c’est ouvert** par un préréglage des règles, **Une tâche suit les horaires de son lieu**, dit une fois avec **Annuler** ; de même pour celles déjà reliées à la fiche quand vous lui donnez des horaires dans Sioul (tapés, cherchés ou choisis sur la carte), jamais quand ses horaires viennent d’un autre programme. Décochez-la et elle le reste, qui que ce soit qui l’ait cochée, son panneau disant qu’elle ne les suit pas, avec **Les suivre** ([Règles](rules.md#presets)). Sur la fiche d’un bureau, **Rappeler…** crée une telle tâche en un appui.

### De jour, par temps sec {#in-daylight-in-dry-weather}

Sous **Où et quand**, à côté de son lieu : **De jour** pose une tâche entre le lever et le coucher du soleil, moins une demi-heure à chaque bout, calculés sur votre appareil pour le lieu de la météo, sans rien demander à un serveur. **Par temps sec** ne la pose qu’aux heures que la prévision dit sèches, avec **Sec encore après** pour ce qui doit rester au sec un moment (un mur peint, le linge étendu). Sec veut dire, sauf si vous le changez dans le ⚙ de la page Tâches ▸ **Par temps sec** : un risque de pluie sous 30 %, pas de pluie qui tombe, 3 °C ou plus, des rafales sous 40 km/h. La prévision est celle que montre la météo, lue heure par heure sur trois jours, puis jour par jour ; sans prévision, ou avec une prévision de plus de douze heures, rien n’est retenu. Quand aucune heure ne convient avant sa date demandée, la tâche est posée ce jour-là à l’heure la moins mauvaise, et sa fiche le dit une fois. **Maintenant** retient une telle étape tant que ses conditions ne tiennent pas, la ligne sous la météo du jour disant quand elles tiendront de nouveau ; proposée, ses raisons disent jusqu’à quand (« Sec jusqu’à 15:00 »). Un préréglage des règles, éteint tant que vous ne l’allumez pas, vous dit quand une nouvelle prévision ne laisse à une tâche aucune heure sèche dans les trois jours qui viennent ([Règles](rules.md#presets)).

### Si vous en avez envie, et quand vous le direz {#if-you-want-and-when-you-say-so}

Une tâche étiquetée `joy` (ce mot anglais, tel quel) est offerte sous **Si vous en avez envie**, jamais proposée comme étape suivante. Une tâche étiquetée `someday` (de même) attend à la fin de la liste, sous **Quand vous le direz**. Aucune des deux ne prend de place dans le plan.

### Le plan {#the-plan}

- **L’ordre** : une tâche ne passe jamais avant ce qu’elle attend. Des tâches qui s’attendent en boucle sont signalées, calmement : « Ces étapes s’attendent l’une l’autre : … L’une d’elles doit passer d’abord. »
- **Une attente en minutes ou en heures** : une attente qui n’est pas un nombre entier de jours (« 30 minutes après », « une heure et demie après ») finit à son heure, comptée depuis le moment où l’étape d’avant a été faite. Jusque-là, l’étape suivante attend, et sa fiche dit jusqu’à quand : « Attend jusqu’à 14:10 ». Entre-temps, la journée place d’autres tâches dans l’intervalle. Une étape qui attend une demi-heure après une autre de la même journée est placée une demi-heure après la fin de celle-ci. Une attente en jours entiers garde son jour, dès sa première heure.
- **L’étape suivante**, parmi les tâches libres de commencer : celle que vous avez commencée ; puis celle dont la date vient le plus tôt, en comptant le travail qui attend derrière elle ; puis votre propre ordre ; puis celle qui en libère le plus ; puis la plus petite.
- **Un rendez-vous et ses étapes** : une tâche peut préparer un rendez-vous (« Aller chez le médecin » pour le rendez-vous « Médecin ») : sur la carte de la tâche, **+ ▸ Libère autre chose** trouve l’événement par son titre, parmi les tâches et les rendez-vous ; sur la carte de l’événement, **+ ▸ À faire avant** trouve une tâche ouverte ou en crée une, autant qu’il en faut. « En faire un rendez-vous » sur une tâche qui a des étapes garde la tâche et la lie au nouvel événement. La date demandée de la tâche devient le moment où le rendez-vous commence (son jour pour une journée entière), et le suit quand il bouge, jamais avant le jour où la tâche commence. Une étape qui a son propre début le suit ; une autre attend le jour du rendez-vous, sauf si elle, une étape plus grande dont elle fait partie, ou la tâche elle-même, a une date à elle plus tôt : elle est alors libre dès maintenant, à faire d’ici là. Le rendez-vous supprimé ou annulé, la tâche et ses étapes attendent une date, et reviennent quand vous en liez un autre. × à côté du rendez-vous le détache. Une invitation ne change jamais : le lien s’écrit dans votre tâche seule. Une tâche d’une liste Google Tasks ne peut pas être liée : Google ne garderait pas le lien. Une étape peut venir **Après le rendez-vous** (son menu dans la tâche) : elle est posée après votre retour, et se dit sous **Au retour** dans la carte du rendez-vous. Une fois le rendez-vous passé, les étapes d’avant encore ouvertes sont mises de côté sans bruit, jamais marquées faites ; les étapes d’après restent, de même qu’une étape qui a sa propre date, un début ou une heure, et une étape ajoutée une fois le rendez-vous passé. Déplacé plus tard, il rend ce qu’il a mis de côté. La carte du rendez-vous liste ce qu’il a mis de côté, sous **Mis de côté après lui**, chacune avec **Reprendre**, de même que la liste des tâches avec **Faites aussi**, même une fois le rendez-vous supprimé.
- **Les étapes** d’une tâche viennent ensemble, dans l’ordre que vous leur avez donné : la première que vous pouvez faire maintenant est l’étape suivante. L’ordre ne fait jamais attendre : vous pouvez cocher d’abord une étape plus loin, et rien ne dit que ce n’était pas dans l’ordre. Pour qu’une étape en attende une autre, donnez-lui une attente. Une étape sans durée à elle compte cinq minutes, et les étapes courtes d’une même tâche qui se suivent sont placées l’une après l’autre, avec une pause après elles. Les autres programmes qui connaissent cet ordre (Nextcloud Tasks, Tasks.org) y montrent vos étapes aussi. Une tâche sans durée à elle est faite avec sa dernière étape : « Fait. « Aller chez le médecin » est fait aussi. », avec **Annuler**. Une tâche qui a sa propre durée garde sa propre coche.
- **Les jours** : chaque tâche va dans les premiers jours qui ont de la place. La place, ce sont vos heures, chaque type pour ses propres tâches : les heures de travail au travail, les heures pour vos démarches à vos démarches ; les loisirs n’ont pas d’heures : ce qui n’est que pour eux ne prend pas de place et n’attend rien ([Heures](hours.md)). Les événements en sont retirés, avec leur **Avant** et leur **Après**, et cinq minutes avant et après chacun ; pas un événement marqué libre dans son agenda (affiché comme disponible), ni une invitation que vous avez déclinée, qui restent affichés dans l’agenda ; chaque étape laisse cinq minutes après elle. L’**Avant** et l’**Après** d’une tâche prennent de la place avec elle. Vos repas, vos siestes et votre nuit sont gardés libres aussi ([Santé](health.md#meals-rest-and-sleep)). Une étape d’une heure au plus n’est jamais coupée ; une plus longue est coupée en morceaux d’au moins un quart d’heure. Une tâche avec un **Avant** ou un **Après** n’est jamais coupée : elle va entière sur un jour dont la place la tient, ou a un jour à elle. Sans aucune heure réglée, la place va du lundi au vendredi, de 09:00 à 17:00. Chaque tâche prend sa durée corrigée ([Combien de temps prennent les choses](time.md#how-long-things-take)), et chaque jour garde un peu de temps libre pour les étapes qui débordent, et une demi-heure pour vous. La place d’aujourd’hui commence maintenant, et la brume ou le brouillard la réduisent. Les jours de repos, et aujourd’hui une fois la journée close, n’en ont pas.
- **Vos dates restent les vôtres.** Les jours que donne le plan sont recalculés à chaque fois, et jamais écrits dans vos tâches. Seul ce que vous réglez est gardé : un jour de début, une date demandée, un ordre, et les heures auxquelles vous fixez des tâches, comme événements de votre agenda.
- **Toujours à jour** : le plan est refait aussitôt que quelque chose dont il dépend change (une tâche, sa durée estimée ou le temps noté pour elle, un événement, un repas ou la nuit, vos heures ou vos jours de repos, la météo du jour, **Travail fini pour aujourd’hui**, ce qu’apportent vos autres appareils ou une synchronisation), ainsi qu’au démarrage de Sioul, toutes les douze heures et à minuit.
- **Adaptatif ou stable**, dans le ⚙ de Tâches, **Comment le plan suit les changements**. *Adaptatif*, sauf si vous le changez, est le plan ci-dessus, refait à chaque changement. *Stable* garde l’ordre du jour tel qu’il a été planifié d’abord, sur tous vos appareils : une nouvelle tâche, une date qui bouge ou une étape qui dure plus changent les jours suivants, pas l’ordre d’aujourd’hui. Seule une étape qui doit commencer aujourd’hui pour tenir sa date passe avant ; une étape faite, remise avec **Pas maintenant**, ou qui attend, laisse sa place. Maintenant dit alors « L’ordre du jour reste celui du premier plan. », avec **Refaire le plan**, qui replanifie la journée à partir de maintenant. Demain repart de zéro.
- **Quand une date ne tiendra pas**, la pastille de la date sur la carte de la tâche prend une couleur chaude et son éditeur le dit : « À ce rythme, le plan finit après le 30 octobre. La faire plus tôt, la réduire ou la confier garderait la date. » Près d’une date demandée, Maintenant dit ce qui tient : « Jusqu’au mercredi 7 octobre : environ 30 min d’étapes, 3 h de place. »

Un rappel vient, une fois, deux jours travaillés avant une date demandée (**Dates demandées : jours travaillés avant**, dans Paramètres ▸ Rappels), et quand une attente est finie (**Une attente finie**, dans Paramètres ▸ Rappels aussi, avec une porte dans le ⚙ de la page Tâches). Un ordinateur dit ces deux rappels quand Sioul est ouvert ou, si vous le demandez, fenêtre fermée, et une tablette les dit aussi. Un téléphone dit une attente finie, à sa fin, Sioul ouvert ou non ; sa carte sur l’écran d’accueil liste les dates demandées à la place ([Paramètres](settings.md#reminders)).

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

Une tâche se termine : **Fait** la ferme. Une **routine** revient : la vaisselle, la lessive, le loyer, le piano. **Fait** termine le tour d’aujourd’hui, et la routine se repose jusqu’au suivant. Rien ne la ferme, sauf vous, avec **Arrêter cette routine**.

- **L’onglet Routines**, le troisième des Tâches, les liste : **Aujourd’hui**, avec la somme de ce que demandent les tours du jour, chacun coché fait d’une pression ; **Au repos**, chacune disant quand elle revient (« revient demain », « quand je veux · la dernière fois samedi »), ramenée à aujourd’hui par ses flèches ; les arrêtées, repliées ; et **Proposées**, les routines que Sioul propose, chacune prise avec **Ajouter**. Sans aucune routine, les propositions sont toute la page. Son en-tête a la recherche, le Domaine et la Catégorie de la liste, et un État à lui (À faire, Au repos, Arrêtées).
- **Son rythme** : tous les tant de jours, de semaines ou de mois, à dates fixes ou depuis la dernière fois ; ou **quand je veux**. Un délai peut suivre la saison : « tous les 2 à 4 jours, selon la saison » pour une fermentation.
- **Pas faite le jour dit**, une routine fait ce que vous avez dit une fois : elle **attend** (le même tour reste ouvert), elle **saute** (son jour passé, le tour s’en va, et rien n’est écrit ni dit : une douche pas prise n’est pas due le lendemain), ou elle **s’ajoute** (son tour grandit à chaque jour qui passe : « environ 30 min », jamais « trois jours de retard », jusqu’à un plafond, et vous le corrigez d’une touche).
- **Assez pour aujourd’hui** : une fois que vous avez travaillé sur un tour, **Pas aujourd’hui** dans **Temporiser…** se lit **Assez pour aujourd’hui**, et ce qui reste attend, s’ajoute ou s’en va, comme la routine le dit.
- **Refaire** : une routine faite aujourd’hui propose **Refaire**, un tour de plus aujourd’hui (deux lessives) ; son rythme ne bouge pas.
- **▶ Pas à pas** : une routine ou une tâche qui a des étapes ou une liste à cocher les joue une à une dans une petite fenêtre au-dessus : l’étape, « Ensuite : … », **Fait**, **Ouvrir**, **Passer**, **Arrêter**. Une ligne avec des minutes (« 10 min Ouvrir le Porche ») a un minuteur ; une ligne sans n’en a pas. **La séquence des heures de démarches**, faite de ce qui est là à chaque fois, est sous **Vos démarches** dans l’onglet, avec ▶ seul.
- **Son temps** : les minutes de chaque tour, et un tour coché sans minuteur compte sa durée habituelle, marquée estimée. La [page Temps](projects.md) donne le temps des routines par domaine, le ménage d’abord.
- **Les bacs** suivent les jours de collecte, pas un rythme à eux. **Ajouter** sur **Sortir et rentrer les bacs** ouvre **Collectes** : l’adresse du calendrier de votre ville, ou les jours à la main (un nom, un jour, toutes les semaines ou une semaine sur deux, cette semaine ou la suivante, une heure), puis **Sortir la veille à partir de** (19:00) et **Rentrer avant** (10:00). Sioul fait un agenda des collectes sur vos appareils (jamais sur un serveur), deux routines du ménage, **Sortir les bacs** et **Rentrer les bacs**, et les deux règles qui les appellent pour chaque collecte : un **Sortir les bacs** par collecte, son bac en case, donc deux bacs le même jour donnent deux tâches, chacune faite avant sa collecte ; les collectes dans leur seule catégorie, **Déchets**. **Rentrer les bacs** attend **Sortir les bacs** de la même collecte : aucun bac sorti, rien à rentrer. Un tour non fait s’en va sans bruit une fois son heure passée. **Une amende s’applique**, décochée sauf si vous la cochez, fait sonner **Rentrer les bacs** une demi-heure avant son heure. Tout ce qui a été fait reste à vous : les jours dans l’agenda, les heures dans la page des règles, la sonnerie sur la tâche.
- Une routine n’a pas de projet, sauf si vous lui en donnez un : son domaine en tient lieu. Les séquences faites avant sont désormais des routines, leurs étapes en liste à cocher, dit une fois avec **Annuler**.
- **Une cuisine et son repas** : **Cuisiner…** dans le menu d’un repas, sur la page Santé, dans l’agenda ou sur la fiche du repas, prend une ligne (« Gratin ») et fait une tâche liée à ce repas ce jour-là. Sur la fiche d’une tâche, **Avant : Dîner, aujourd’hui** dit son repas ; un appui propose les repas d’aujourd’hui et de demain, le repas de chaque jour pour une routine (« Dîner, chaque jour »), et **Retirer** ; **+ Détail** ▸ **Avant un repas** lie une tâche qui n’en a pas. Le plan pose la cuisine dans le temps que le repas garde pour le préparer, finie quand vous commencez à manger, et ce temps ne prend pas de place en plus : une cuisine plus longue commence plus tôt, jamais par-dessus un autre repas, la nuit ou un rendez-vous, et deux cuisines pour un même repas viennent l’une après l’autre. Quand le repas bouge, sa cuisine bouge avec lui. Quand le repas d’un jour est enlevé, fini ou mangé plus tôt, une cuisine liée à ce jour devient une tâche ordinaire ; le tour d’une routine attend son repas, et s’en va avec lui une fois le repas fini, sans un mot. Un repas garde son nom quand un autre est ajouté ou retiré : une cuisine reste avec son propre repas. **Je mange** termine une cuisine que vous avez commencée (son minuteur, ou **Commencée**), par une règle que vous pouvez éteindre ; une cuisine jamais commencée reste telle quelle. Seules vos propres cuisines suivent vos repas : la tâche d’une autre personne dans une liste que vous partagez ne les suit jamais. Le repas lui-même ne bouge jamais, ne raccourcit jamais et ne reçoit jamais de tâche à cause d’une cuisine.

#### Pourquoi cela fonctionne ainsi {#routines-why}

- Le travail qui revient est une autre sorte de travail : il s’use à mesure qu’il est fait et ne finit jamais. Une liste qui le marque en retard compte ce qui n’a pas été fait, et un décompte des manques fait abandonner (Silverman & Barasch 2023) ; un jour manqué ne nuit pas à une habitude (Lally et al. 2010). Rien n’est donc en retard, rien n’est compté contre vous, et ce qui attend se dit comme du travail à prévoir, en minutes, avec « environ ».
- Tenir des comptes est un travail qu’on abandonne (Epstein et al. 2015) : le temps vient de la coche, jamais d’un devoir de lancer un minuteur.
- Qu’une durée qui grandit en minutes soit vécue avec calme n’a pas été testé : c’est un choix de conception de Sioul, que vous pouvez retirer de chaque routine.
- Un repas n’est pas une tâche (Kinnaird et al. 2019 : pour les personnes autistes, planifier et faire les choses dans l’ordre est un obstacle pour manger, et les repas sautent quand l’énergie manque) : un devoir levé par chaque repas ajouterait une chose à rater. Le repas garde donc son temps, et une cuisine n’est une tâche que lorsque vous en liez une, dans le temps que le repas garde déjà.
- Une collecte est un fait de votre ville, pas une tâche à vous : c’est un événement, que tout programme d’agenda lit, et un jour férié qui la déplace déplace les deux gestes. Le calme est la règle par défaut, car une amende est un coût et non une personne qui dépend de vous ; la sonnerie est là pour qui la veut.

#### Comparé à d’autres applications {#routines-compared}

Lu le 23 décembre 2026, sur les pages de chaque application sauf mention contraire.

| | Sioul | Tody | Sweepy |
|---|---|---|---|
| Un seul tour ouvert, jamais une pile | ✓ | ✓ | ? |
| Compté depuis la dernière fois | ✓ | ✓ | ? |
| Ce que fait un tour pas fait, dit par routine (attend, saute, s’ajoute) | ✓ | ✗ | ✗ |
| Le retard dit en jours ou en couleur | ✗ (jamais) | ✓ (« 5 days overdue », rouge) | en partie (indicateurs) |
| Séries, points ou classement | ✗ (jamais) | ✓ (classement) | ✓ (points, séries) |
| Temps par tour, estimé quand il n’est pas chronométré | ✓ | ✗ | ✗ |

Sources : todyapp.com et sweepy.com (pages lues le 23 décembre 2026).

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
- **Icônes et couleurs des catégories** : chaque catégorie peut montrer une icône avant son nom, et une couleur si vous en voulez une (**Icône et couleur…**, le même bloc que pour les thèmes des courriels). Les tâches et les événements partagent leurs catégories : une catégorie a la même allure dans les deux ; « Admin » et « admin » n’en font qu’une.
- **Listes de tâches** : chaque liste qui ne contient que des tâches, et sous elle d’où elle vient : votre compte et son serveur, celle de Sioul sur vos appareils, ou un compte qui n’est plus dans Sioul ; et quelle extension y met ses ensembles, s’il y en a une. La vôtre se renomme ici et sur son serveur à la prochaine synchronisation, avec Annuler. **Supprimer…** ouvre une fiche qui dit combien de tâches elle contient et ce que son serveur en garde, et propose de les déplacer d’abord vers une autre de vos listes, ou de les supprimer avec elle ; une copie de la liste est mise de côté avant qu’elle parte, le chemin du retour, dans Agenda ⚙ ▸ **Copies des agendas supprimés** ([Vos agendas sur leurs serveurs](agenda.md#agendas-on-their-servers)). Une liste de cet appareil seul part de tous vos appareils. Une liste que quelqu’un d’autre partage avec vous a **Ne plus l’afficher…** à la place, et celle d’un compte que vous n’avez plus est supprimée de cet appareil seulement. **Nouvelle liste de tâches…** en crée une, sur le compte que vous choisissez, sous le nom que vous tapez. Un agenda qui prend aussi des événements se renomme et se supprime avec les agendas, dans Agenda ⚙ ▸ **Vos agendas**, et n’est pas listé ici ; à qui est une liste, à quoi elle sert et qui la voit restent là aussi, et une liste qui ne prend que des tâches s’y renomme et s’y supprime aussi depuis ses Détails….
- **Une tâche sans durée compte** tant de minutes : 30 sauf si vous le changez, de 5 à 240.
- **Les nouvelles tâches vont dans** : la liste sur laquelle s’ouvre le formulaire d’une nouvelle tâche (une autre peut s’y choisir), et où vont les nouvelles tâches des agents d’IA. La liste décide qui peut voir une tâche, puisqu’une liste peut être partagée.
- **Ce à quoi sert une nouvelle tâche** : *Selon les heures, dans ce que permet sa liste* (sauf si vous le changez) ou *Selon sa liste* ([Une nouvelle tâche](#a-new-task)).
- **Les créneaux vont dans** : l’agenda des tâches que vous fixez à une heure ; sauf si vous en choisissez un, l’agenda où vont les nouveaux événements (« Tâches planifiées » à côté de la liste de chaque tâche si vous en avez un d’avant ; pour une liste gardée sur cet appareil seulement, un agenda de cet appareil seul), sinon le moment reste sur la tâche même. Sioul n’en crée jamais de lui-même.
- **Une alarme dans chaque créneau** : désactivée sauf si vous l’activez ; cinq minutes avant lui, dans les créneaux faits ou déplacés à partir de là.
- **Dossier des pages des journées** : où [la page de la journée](#the-day) garde chaque jour écrit, dans votre dossier de notes ; « Journées » sauf si vous le changez.
- **Entrée sur la page de la journée** : *Une ligne, telle quelle* (sauf si vous le changez) ou *Une tâche*.
- **Une attente finie ↗** : ouvre sa ligne dans [Paramètres ▸ Rappels](settings.md#reminders).
- **Ce que tient une journée** ([plus haut](#what-a-day-holds)) :
    - **Partir de** : *Comme maintenant*, *Plus léger* ou *Bien plus léger* ;
    - **Jours dont le plan apprend** : 28 sauf si vous changez, de 14 à 90 ;
    - **Des journées égales** : désactivé sauf si vous l’activez ;
    - **Du temps pour vous** : activé sauf si vous le désactivez ;
    - **Comment le plan suit les changements** : *Adaptatif* sauf si vous le changez, ou *Stable* ([Le plan](#the-plan)).
- **Ce qui est du travail** et **Ce qui est à vous** : les catégories qui disent à quoi sert une tâche ([Heures](hours.md)).
- **Code**, en dernier, seulement là où le connecteur GitHub propre à Sioul (Sioul 0.1.0 et avant) était activé : « GitHub vient désormais par une extension. », avec **Activer**, qui apporte les mêmes tâches dans la même liste, avec le jeton que Sioul garde déjà (si cette connexion échoue, hors ligne par exemple, **Se connecter…** de l’extension reprend ce jeton). D’ici là, ces tâches restent telles quelles et ne sont plus mises à jour. Les tickets et pull requests de GitHub viennent désormais par [son extension](settings.md#extensions), dans une liste que vous choisissez.

### Une date demandée et son heure {#a-date-asked-and-its-hour}

Une date demandée est un jour, et elle peut avoir une heure : le champ à côté de **Date demandée** dans le formulaire. Il dit **Sans heure** tant que vous n’en donnez pas, et ce mot est le bouton pour y revenir. Une date ne reçoit jamais une heure que vous ne lui avez pas donnée. Un champ **Peut commencer le** ou **Date demandée** vide montre un exemple, 2026-10-05, se tape depuis sa première place où que vous cliquiez, et ouvre son mois sur aujourd’hui ([Un jour et une heure](agenda.md#a-day-and-an-hour)).

- Une heure veut dire « fait pour cette heure-là ». Elle ne tient aucun temps et ne dessine aucun bloc : « Pour le 30 octobre, 16:00 : encore trois semaines ». Le plan place la tâche avant elle, et le rappel la dit.
- Une tâche demandée pour aujourd’hui est posée aujourd’hui, avant son heure, dans les heures qui vous restent, même quand le budget du jour est pris par ses rendez-vous : le jour de sa date, le budget cède, vos heures non. Ce que vos heures ne tiennent pas reste dans la liste du jour, sans heure, jamais reporté à un autre jour tant qu’aujourd’hui dure. Quand les rendez-vous remplissent à eux seuls la journée, elle le dit : « Aujourd’hui tient moins : ses évènements comptent déjà. »
- Quand une date tombe avant le début de la tâche, ou au même moment, le formulaire le dit et ne garde rien tant que vous n’avez pas changé l’un des deux. Un début et une date le même jour tiennent : la journée contient les deux.
- Une liste sur Google Tasks ne garde que le jour (« the time portion of the timestamp is discarded », dit sa documentation) : son formulaire ne propose pas d’heure.

### Une tâche avant un événement {#a-task-before-an-event}

Sur la carte d’une tâche, **+ ▸ Libère autre chose** ouvre un champ : les mots tapés trouvent les tâches ouvertes et les événements par leur titre, dans tous les agendas, celui d’une personne aussi. Sur une nouvelle tâche, ce que vous choisissez est lié dès que la tâche est créée. Chaque ligne dit son agenda. Un événement qui se répète vient par ses trois prochaines dates, chacune disant « mar. 10 nov. 11:00 » : un clic lie la tâche à cette date. Une invitation à quelques dates seulement de la réunion de quelqu’un d’autre aussi.

- La tâche se lit alors « Avant : Réunion d’équipe, mar. 10 nov. 11:00 », et la carte de cette date la range sous **À faire avant**, cette date seule. Plusieurs tâches peuvent venir avant une même date.
- Sa date demandée devient le début de cette date, et la suit si elle bouge. Une date que vous lui donnez vous-même tient, et le lien reste.
- Seule la tâche est écrite. Le fichier de l’événement reste tel quel : les invités d’une réunion n’entendent rien, et un agenda que vous lisez seulement peut avoir des tâches avant ses événements.
- Une fois cette date passée, la tâche pas faite, elle reste ouverte et se lit « Était avant : … ». Rien ne la marque, rien ne la compte, et elle ne bouge jamais d’elle-même. Un bouton, **Le suivant : jeu. 12 nov.**, la déplace. Une date annulée, ou disparue parce que la série a changé d’horaire, se dit de la même façon : la tâche garde sa date, **Le suivant** est proposé, et rien n’est supprimé.
- Liée à un événement d’une seule date, une tâche prend aussi le début de cet événement comme date, avec son heure. Une tâche liée avant cela garde la date qu’elle a.
- Une liste sur Google Tasks ne garde aucun lien : son formulaire n’en propose pas.
- Une tâche liée à une date d’une série reste avec cette date jusqu’à ce que vous la déplaciez.
- **À partir de quand, pour quand.** Une tâche liée peut dire à partir de quand elle peut être faite et pour quand, chaque fois à partir de l’événement : « à partir de 19:00 la veille, pour son début », ou « à partir de sa fin, pour 10:00 ce jour-là ». Son début et sa date demandée en sont tirés, et suivent l’événement. Un agent d’IA que vous connectez les lit et les écrit sous `appointment_from` et `appointment_by`.
- **Chaque fois.** Pour une chose à faire avant (ou après) chaque date d’un événement qui revient, comme sortir les bacs avant chaque collecte, faites une règle dans la page Règles : quand un événement de cet agenda a une date dans la semaine, appeler un modèle. Chaque date reçoit sa propre tâche, faite à partir du modèle, liée à cette date, avec sa fenêtre, faite avant elle : plusieurs événements le même jour donnent plusieurs tâches. Avec **Chaque tâche porte le nom de son événement en case**, le nom de l’événement est une case de sa tâche. Deux appareils ne la font qu’une fois.

#### Pourquoi cela fonctionne ainsi {#why-each-time}

Une tâche qui revient à côté d’un événement qui revient copierait le rythme de l’événement et s’en écarterait au premier jour férié. Une tâche à part pour chaque date suit sa propre date, peut recevoir des choses à elle (« cette fois : … »), et s’en va avec cette date, tandis que le modèle garde ce qui est pareil à chaque fois.

### Tâches confiées à d’autres {#tasks-given-to-others}

Sur une liste que vous partagez, une tâche assignée à d’autres personnes et pas à vous est la leur : Sioul ne la met jamais dans votre plan. Elle n’est jamais l’étape de Maintenant, jamais dans La journée ni dans le Jour de l’agenda ; sa date demandée n’est pas dans votre agenda, et elle n’en demande aucun rappel. Une tâche qui vous nomme, ou qui vous nomme avec quelqu’un d’autre, est la vôtre. Une tâche qui ne nomme personne est la vôtre dans une liste à vous, et à personne dans une liste que quelqu’un d’autre partage avec vous : elle reste hors de votre plan et de vos vues, comme les leurs. Une étape qui ne nomme personne revient à qui sa tâche plus grande est assignée ; une étape qui vous nomme est la vôtre, même dans une tâche confiée à quelqu’un d’autre, et elle entre dans votre plan.

Liste, Tableau et Gantt montrent vos tâches. Le filtre des personnes dit qui, en un mot ou deux : il commence sur **Moi**, vos tâches seules. Son menu donne ensuite chaque autre personne à qui des tâches sont confiées, avec combien (« Alex · 20 »), puis **Personne**, les tâches confiées à personne, puis **Tout le monde sauf moi**, les tâches confiées à d’autres seulement, puis **Tout le monde**, toutes les tâches, à qui qu’elles soient assignées. Ces deux derniers sont votre choix, jamais réglés d’eux-mêmes, gardés jusqu’à ce que vous les changiez, et quand les filtres sont repliés sur un téléphone la page dit lequel, pour que les tâches des autres ne soient jamais une surprise. Une personne montre chaque tâche qui lui est assignée, celles qui ne sont confiées qu’à elle comprises. Un agent d’IA que vous connectez demande de la même façon (`assigned` : « me », par défaut, « nobody », « others », « anyone », ou l’adresse de quelqu’un). Leurs tâches restent des tâches comme les autres : vous pouvez les ouvrir, les changer ou les finir, et une tâche à vous qui attend l’une d’elles attend qu’elle soit faite.

Sioul vous reconnaît aux fiches et aux adresses électroniques de votre propre page, **Vos coordonnées**, et aux adresses de vos comptes. Quand il ne connaît ni les unes ni les autres, chaque tâche reste la vôtre : rien n’est laissé hors sur une supposition.

### Non négociable {#not-negotiable}

Certaines choses doivent être faites avant une heure, quelle que soit la journée : avant de quitter la maison à 8:10, les enfants habillés, les sacs prêts, les fenêtres fermées. L’interrupteur **Non négociable**, dans l’étiquette de sa date (où une date lui donne son sens), la garde à sa date demandée et avant son heure. Elle ne devient pas un rendez-vous : rien n’est écrit dans vos agendas, et son heure reste « fait pour cette heure-là ».

- Donnez à la tâche une date demandée, avec une heure quand elle doit être faite avant une heure. Sans date, rien ne la retient, et l’interrupteur le dit.
- Une liste de choses à faire avant de partir est une tâche avec des étapes : l’interrupteur sur la tâche retient chaque étape, dans leur ordre.
- Le plan la garde ce jour-là quoi que contienne la journée : une journée pleine, de brume ou de brouillard, plus d’étapes lourdes que la journée n’en prend, un jour de congé. Son temps est pris sur ce jour, donc le reste de la journée s’allège, et d’autres étapes vont à des jours suivants quand il le faut. Maintenant le dit une fois : « Avant 08:10, ce qui ne peut pas attendre passe en premier. Pour faire de la place, le plan a déplacé d’autres étapes d’aujourd’hui à des jours suivants. »
- La journée dispose ses étapes l’une après l’autre, la dernière finissant à son heure, même avant que vos heures commencent. Quand quelque chose est sur le chemin, un repas ou un événement, elles vont l’une après l’autre dans le temps libre avant lui. Rien n’en est laissé de côté.
- Sur Maintenant, ses étapes viennent en premier, dans l’ordre, par brouillard aussi et avant que vos heures commencent, avec la raison « Elle ne peut pas attendre : avant 08:10. » **Pas maintenant** la met toujours de côté quand vous le choisissez.
- Avant un rendez-vous : une tâche liée à un événement ([Une tâche avant un événement](#a-task-before-an-event)) et marquée ainsi finit quand vous partez, ses trajets comptés.
- Une fois son heure passée, l’interrupteur ne retient plus rien : la tâche, si elle n’est pas faite, redevient une tâche ordinaire. Rien ne la marque, rien ne la compte.
- Une liste sur Google Tasks ne garde pas cette marque : l’interrupteur y est grisé.
- Un agent d’IA que vous connectez la lit et l’écrit sous le nom `non_negotiable`.

### Une tâche qui revient {#a-task-that-comes-back}

Arroser les plantes, sortir les poubelles, faire la lessive : une tâche qui revient est une seule tâche, avec beaucoup de tours. Cochée faite, elle revient à son tour suivant, de nouveau ouverte.

- **Quand vous voulez.** Le piano, le repassage, une lessive : une [routine](#routines) que vous faites de temps en temps, jamais à date fixe, faite dans l’onglet **Routines**. Elle reste hors de votre plan et de vos listes ; ses flèches dans l’onglet, ou ses premières lettres dans la ligne de nouvelle tâche (**Routine : …**), l’appellent pour aujourd’hui. Faite, elle se repose de nouveau. Sa fiche dit combien de temps elle prend d’habitude et la dernière fois : « 35 min d’habitude, la dernière fois samedi ».
- **À quel rythme, et depuis quand.** Dans l’éditeur de sa date, **Revient** prend un nombre et une unité : tous les jours, tous les 14 jours, toutes les 2 semaines, tous les mois, tous les ans ; 0, elle ne revient pas. À côté, **Compté** dit depuis quand : **À dates fixes** (les poubelles le mardi, le loyer le 5) ou **Depuis la dernière fois** (les draps, le levain : faite avec deux jours de retard, le tour suivant vient 14 jours après). L’étiquette de la date le dit en mots : « Tous les 14 jours, depuis la dernière fois ».

- **À son jour du mois.** Une tâche demandée pour le 31 vient le 28 en février, et de nouveau le 31 en mars : chaque tour est compté depuis le jour où la série a commencé, jamais depuis le tour d’avant. Une tâche du 29 février vient le 28, et de nouveau le 29 une année bissextile. Changez ses dates ou sa façon de revenir, et la série repart du jour que vous donnez.
- **Pas faite à son jour**, le même tour attend ; les tours ne s’empilent jamais, et rien n’est en retard.
- **Sa liste à cocher et ses étapes s’ouvrent de nouveau** à chaque nouveau tour : le sac préparé lundi dernier repart sans rien de coché.
- **Le temps passé est celui de ce tour** : « 8 min aujourd’hui », jamais la somme de tous les tours, et une tâche de chaque jour chronométrée une fois est prévue à sa pleine durée le lendemain.
- **Un jour chargé**, quand la journée ne peut pas tout contenir, ce qui cède d’abord est un tour dont vous avez dit qu’il peut être sauté : il n’est pas prévu ce jour-là, reste proposé si vous le voulez, et est sauté une fois la journée finie si vous ne l’avez pas fait. Ensuite, un tour dont vous avez dit qu’il attend passe au jour suivant qui a de la place. Une tâche qui a une version longue prend sa version courte avant que son tour ne bouge.
- **Pas aujourd’hui**, sur une tâche qui revient chaque jour, saute ce tour : la ligne d’état le dit, avec **Annuler**, et elle revient demain, son tour suivant. Sur une tâche qui revient moins souvent, **Pas aujourd’hui** la remet à demain, le tour attendant.
- **Ce qui l’attend attend un tour.** Étendre le linge attend la lessive de ce jour, jamais celle de demain : une fois la lessive faite, le linge est libre le jour même. Avec la lessive tous les deux jours et le pliage chaque jour, un jour sans lessive le pliage n’attend rien. Une tâche à faire une fois qui attend une tâche qui revient est libre dès qu’un tour est fait après sa création. Une attente « une semaine après » compte depuis le tour fait, et son rappel vient alors.
- **Un tour sauté emporte ce qui l’attendait.** **Pas aujourd’hui** sur la lessive fait passer aussi l’étendage à son tour suivant, et le pliage après lui. **Pas aujourd’hui** sur l’étendage laisse la lessive facultative ce jour-là : toujours proposée, jamais prévue, sauf si autre chose l’attend ou si elle ne peut pas attendre. Chacun est dit sur la ligne d’état avec **Annuler**, et l’**Annuler** du tour sauté les remet avec lui. Ce sont deux règles que vous pouvez éteindre dans la page Règles : **Un tour sauté fait sauter ce qui l’attendait** et **Un tour sauté rend facultatif ce qu’il attendait**.
- **Abandonnée pour de bon**, une tâche retient ce qui l’attend : ce qui l’attend n’est plus proposé ni prévu. Sa fiche dit que ce qu’elle attend a été abandonné (« Attend : Lancer la lessive, abandonnée »), avec deux boutons sous cette attente : **Abandonner aussi**, et **N’en a plus besoin**, qui retire l’attente.
- **Non négociable** : ce qu’attend une tâche qui ne peut pas attendre ne peut pas attendre non plus, ce jour-là.
- Un agent d’IA que vous connectez lit son dernier tour (`turn`), sa fréquence (`every`) et la façon dont son tour suivant est compté (`rhythm`), et lit et fixe le jour où elle est facultative (`optional_on`).

### Ailleurs dans Sioul {#elsewhere-in-sioul}

- **Un agent d’IA que vous connectez** ([Avec un agent d’IA](ai-agent.md)) peut lire vos tâches, en ajouter et les marquer faites, dans les fichiers de cet appareil ; quand vous le demandez, il les change aussi, les supprime ou les déplace, avec leurs étapes et leur liste à cocher, chaque changement dit dans la fenêtre avec **Annuler**. Il ne voit les tâches d’un projet qu’une fois ce projet ouvert aux agents. Ce qu’il fait de ce qu’il lit dépend de l’agent.
- **En ligne de commande** : `sioul tasks` et `sioul focus` font ce que fait la page ([plus bas](#from-the-command-line)).

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

- Une seule étape suivante, petite, avec un quand : les plans « Quand X, je fais Y » augmentent le passage à l’acte (Gollwitzer & Sheeran 2006). Trop d’options pèsent surtout quand choisir est difficile (Chernev, Böckenholt & Goodman 2015).
- Rien en retard : se pardonner d’avoir procrastiné a réduit la procrastination ensuite (Wohl, Pychyl & Bennett 2010).
- Découper une tâche permet de la commencer, et rend son estimation plus juste (Kruger & Evans 2004).
- Le temps rendu visible, sans tic-tac : un entraînement avec minuteurs visuels et plannings a aidé des enfants avec un TDAH à gérer le temps, le tout testé ensemble (Wennberg et al. 2018).
- Une ligne pour noter où l’on s’est arrêté libère l’esprit pour la suite (Leroy & Glomb 2018).
- En fond : deux tâches se gênent le plus quand elles puisent dans la même ressource (Wickens 2008). Attendre une construction prend la tête, cirer des chaussures prend les mains : la charge garde donc les coûts de la tête de la tâche en fond et laisse tomber celui du corps. Que ce partage corresponde au ressenti d’une journée n’a pas été testé : un choix de conception de Sioul, fondé sur ce constat.
- Un rappel dit une fois, à une heure choisie, retenu par « Ne pas déranger » : les interruptions coûtent même ignorées (Mark, Gudith & Klocke 2008), il n’en devient donc jamais une de plus. Revenir vérifier par soi-même est le coût qu’il enlève ; qu’il l’enlève n’a pas été mesuré. Sa ligne garde où vous en étiez (Leroy & Glomb 2018).
- Un jour et une heure au clavier seul ou au pointeur seul : aucune étude ne compare les façons de régler une heure, le panneau est donc une déduction, appuyée sur ce que demandent les WCAG 2.2 ([constat 71, en anglais](https://sioul.aurelienpierre.com/dev/research.html)).
- Certains jours, on peut moins, et il n’y a que vous pour savoir lesquels (Raymaker et al. 2020 ; Chen, Meng & Nie 2026).
- La page de la journée : écrire une intention aide à la mener à bien, et noter vite compte plus que classer ; la plupart des notes courtes ne sont jamais cherchées, et leurs auteurs les comprennent pourtant encore (Bernstein et al. 2008 ; Van Kleek et al. 2011). Qu’un bullet journal aide les personnes avec un TDAH ou autistes ne repose que sur des témoignages : aucune étude n’en a testé un. Les outils qui demandent de l’entretien sont abandonnés et laissent de la culpabilité (Liu et al. 2026) ; la page ne demande donc rien : aucune invitation à écrire (écrire sur commande fait du mal à certaines personnes : Sbarra et al. 2013), aucun titre, aucun type, rien de reporté à minuit.
- Un compte qui cache est un mur : chaque « 3 de plus » ouvre ce qu’il compte, et une tâche demandée pour aujourd’hui reste dans la liste du jour quoi que le plan fasse du reste. Qu’une liste entière du jour pèse moins qu’une liste cachée quand la journée doit être faite n’a pas été testé : c’est une règle de Sioul.
- « Fait » ne demande rien : il dit les minutes qu’il compte, mesurées ou « environ 20 min » d’après l’estimation, et un appui les corrige. Les demander à chaque coche serait une corvée de plus (Liu et al. 2026) ; une estimation n’est jamais facturée.
- Clore le travail en donnant une place à ce qui reste aide à le laisser le soir (Smit 2016), et une liste pour le lendemain écrite au coucher a aidé à s’endormir plus vite (Scullin et al. 2018). Une réponse par jour sur la façon dont il s’est passé est ce qu’il faut à un plan pour apprendre ce qu’une journée peut tenir, plutôt que ce que vous faites d’habitude.

- Une tâche avant un événement n’écrit rien dans l’événement, parce qu’un serveur dit à chaque invité tout changement d’une réunion (RFC 6638). Aucune norme ne nomme une date d’un événement répété dans un lien (RFC 5545, RFC 9253) : la tâche le porte, sur une ligne propre à Sioul, et écrit sa date en clair, là où tout programme CalDAV la lit. Qu’aucun programme ne perde cette ligne, ou ce qu’il fait s’il la perd, n’a pas été testé.
- Une date passée ne déplace rien d’elle-même : une tâche porte sur cette réunion-là, et laquelle vient ensuite, c’est à vous de le dire. C’est une règle de conception de Sioul, pas un résultat : aucune étude n’a été trouvée là-dessus.
- Une vue complète sert à gérer, aussi ne cache-t-elle rien ; seul l’onglet calme, Maintenant, suit vos heures. Une règle de conception de Sioul aussi : se battre avec une page pour tout voir pèse plus que de tout voir.
- Non négociable est une exception que vous faites, jamais une que Sioul fait pour vous. Le plan juge une journée selon ce que vous pouvez faire, et certaines choses, le sac d’un enfant avant l’école, ne peuvent pas attendre un meilleur jour. Son temps est pris sur ce jour plutôt qu’ajouté, pour que la journée reste aussi légère que possible. Une règle de conception de Sioul, pas un résultat.
- Un plan qui bouge tout seul peut être une charge en soi, et un plan qui ne bouge jamais trompe : les recommandations du W3C sur l’accessibilité cognitive demandent de la constance et la maîtrise du moment où le contenu change (W3C 2021) ; un plan stable est donc à un choix près, et l’adaptatif reste le réglage par défaut. Lequel aide qui n’a pas été essayé.

Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 6 à 23, 71, 72, 73 et 99, et dans [Ce que tient une journée (en anglais)](https://sioul.aurelienpierre.com/dev/capacity.html).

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
| Une tâche en une ligne tapée | ✓ | ✓ | ✓ | en partie⁸ | en partie⁹ |
| Vues en tableau et en frise chronologique | ✓ | en partie¹⁰ | ✓¹¹ | ✗ | ✗ |
| Un minuteur de concentration | ✓ | ✗¹² | ✓ | ✗ | en partie¹³ |
| Rien de compté contre vous : ni retard en rouge, ni points | ✓ | ✗¹⁴ | ✗¹⁵ | ? | ✗¹⁶ |
| Une revue de fin de journée | ✓ | ✗ | en partie¹⁷ | ✗¹⁸ | ✗ |
| Des rappels selon le lieu | ✗ | ✓¹⁹ | ✓²⁰ | ✗²¹ | ✓ |
| Listes partagées, tâches confiées à d’autres | ✓²² | ✓ | ✓ | ✓ | en partie²³ |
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
22. Une liste partagée sur votre serveur CalDAV, ses tâches assignées à des personnes par leurs fiches de contact, sans qu’aucune invitation ne parte ; une tâche assignée à d’autres seulement reste hors de votre plan ([Tâches confiées à d’autres](#tasks-given-to-others)). Les tâches d’un enfant, chacune prise par vous ou par l’autre parent, à qui Sioul le demande ([Agenda, Les événements des enfants](agenda.md#childrens-events)).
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

D’autres en font plus par endroits : les rappels selon le lieu (Todoist, TickTick, Tasks.org) ; des tâches chiffrées de bout en bout entre les appareils (Tasks.org avec EteSync, OmniFocus) ; la pause de midi et les trajets protégés de Reclaim.ai dans des agendas partagés ; la limite de charge en heures de Sunsama ; les minuteurs visuels de Tiimo à chaque étape ; des applications sur chaque plateforme et de nombreuses intégrations (Todoist). Sioul prévient aussi, une fois, quand une date demandée ne tiendra pas, comme Motion et Reclaim 2.0 : la ligne sur le rouge et les comptes porte sur la couleur et le compte, pas sur cet avertissement.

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
| Attend, avec un délai (« la réponse vient sous deux semaines ») | `X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:<UID>`, dans la tâche qui vient d’abord (RFC 9253 §4). Écrit par `sioul tasks import`, et par **Puis attendre** dans le formulaire ; en mois, `GAP=P62D;X-SIOUL-GAP-MONTHS=2` (31 jours par mois pour les programmes qui ne connaissent pas les mois : jamais moins) ; sa durée la plus longue et ce qui se passe à sa fin à côté, `X-SIOUL-GAP-MAX=PT45M;X-SIOUL-GAP-END=RING` (un programme qui ne les connaît pas lit la durée la plus courte seule). Lu de tout programme sous la forme propre à la RFC 9253 aussi (`RELATED-TO`), `NEXT` aussi |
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
- **Un plan stable** (`[planning] pace = "steady"`) : le premier plan de la journée garde les tâches qu’il pose aujourd’hui, dans son ordre (`kept` dans `today.toml`, qui voyage avec le reste de la journée) ; les plans suivants les classent d’abord dans cet ordre, après une tâche dont le dernier départ possible est aujourd’hui, puis les autres comme d’habitude. **Refaire le plan** l’oublie, et le plan suivant garde le sien.

### La sécurité, précisément {#security-precisely}

- CalDAV seulement en HTTPS : une adresse `http://` est refusée. TLS par rustls, avec les certificats racines de votre système.
- Les mots de passe dans le trousseau du système : le Secret Service (KWallet, GNOME Keyring) sous Linux, le Trousseau d’accès sous macOS, le Gestionnaire d’identification sous Windows, le KeyStore d’Android.
- Google : OAuth 2.0 pour les applications natives (RFC 8252) avec PKCE (RFC 7636, S256), par une adresse de bouclage sur un port au hasard ; le jeton de rafraîchissement dans le trousseau, le jeton d’accès en mémoire seulement.
- Le partage entre vos appareils : chaque enregistrement scellé avec XChaCha20-Poly1305 (un nonce aléatoire de 24 octets chacun, lié à sa place), sous une clé tirée de votre phrase de passe par Argon2id (64 Mio, 3 passes) et gardée dans le trousseau de chaque appareil. La partie **Temps** porte le temps noté, la séance en cours, les revues du jour, la météo du jour et où vous en étiez ; **Listes gardées ici** porte les listes de tâches gardées sur cet appareil ([Le partage](sharing.md#what-it-protects-and-what-it-cannot-hide)).
- Les fichiers, sous Linux : les revues dans `~/.local/share/sioul/reviews/`, le temps dans `~/.local/share/sioul/time/`, en TOML lisible ; ailleurs, les dossiers de données du système.
- GitHub, par son extension : son API REST, en lecture seule, avec un jeton à portée limitée gardé dans l’entrée du trousseau de l’extension ; les tickets arrivent dans une liste que vous choisissez ; une tâche que vous y avez déjà avec le lien du ticket est marquée comme celle de l’extension plutôt que refaite.

### En ligne de commande {#from-the-command-line}

```
sioul tasks [now]                      the next step, why, and the one after it
sioul tasks list [--by project|list] [--done] [words]
sioul tasks search [words] [--which both|tasks|events] [--project <id>] [--from <day>] [--to <day>]
sioul tasks board | timeline [--project <id>] | show <task>
sioul tasks add "Call the tax office tomorrow ~15m #taxes" [--list <account/id>] [--parent <task>] [--after <task>] [--no-sync]
sioul tasks move <step> [--before <step>] | parent <task> <bigger|none> | attach <task> <event|none> [--on <day or time>]
sioul tasks done | start | not-now | not-today | again <task>
sioul tasks weather clear|haze|fog
sioul tasks lists | new-list <account|local> <name> [--events] [--color <colour>]
sioul tasks import <file.toml> [--dry-run] [--no-sync]
sioul focus start <task> [--minutes 25] | status | stop [--done] [--note "…"]
sioul focus background [<task>] [--minutes <n>] [--note "…"] | back <task> | more <task> [--minutes 10]
sioul focus ask <task> "<words>" [--by <name>] | leave <task>
```

Une tâche se nomme par son UID ou le début de son titre. `sioul tasks import` prend un plan écrit dans un fichier TOML, attentes avec délai comprises : [son format (en anglais)](https://sioul.aurelienpierre.com/dev/tasks.html#importing).
