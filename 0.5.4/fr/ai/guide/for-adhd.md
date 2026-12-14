
# Sioul pour les personnes avec un TDAH {#for-adhd}

« Tout ce que j’ai à faire est dans ma tête en même temps, sans ordre, et la seule chose à faire maintenant s’y perd. »

Sioul ne peut pas mettre d’ordre dans une tête, et n’essaie pas. Il donne au fouillis une place hors d’elle. Vous dites tout à un agent d’IA que vous connectez, avec vos propres mots et dans n’importe quel ordre. L’agent l’écrit dans Sioul en tâches, rendez-vous, étapes de quelques minutes et listes à cocher, chacune liée à son projet, et la fenêtre de Sioul montre chaque changement avec **Annuler**. Sioul vous donne ensuite une prochaine étape avec la raison pour laquelle elle vient maintenant, pose votre journée autour de vos rendez-vous, et montre le temps comme une chose que l’on voit. Cette page relie les places qui le font en une mise en place et une journée ; chaque étape finit par la page qui dit le reste.

## Avant de commencer {#before-you-start}

- **Sioul n’est pas un traitement.** Il ne diagnostique rien, ne traite rien et ne remplace aucun soin : l’évaluation et les soins du TDAH reviennent à un clinicien ([NICE NG87](https://www.nice.org.uk/guidance/ng87) au Royaume-Uni). Ce qu’il peut être, c’est l’un des changements autour de vous que le NICE appelle des aménagements de l’environnement, qui conviennent à une personne et pas à une autre ; si Sioul vous convient, vous êtes la seule personne à pouvoir le dire.
- **Sioul ne vous demande rien sur vous.** Aucun diagnostic n’est nécessaire, aucun n’est demandé, et rien n’est déduit de ce que vous faites. Tout ce qui est sur cette page marche pour quiconque a la tête pleine.
- **L’agent est le logiciel de quelqu’un d’autre.** Ce qu’il lit va à l’entreprise qui fait tourner son modèle, selon votre propre accord avec elle. Sioul décide de ce qu’il peut lire et écrire : chaque projet comme le dit son interrupteur, et rien d’un projet que vous gardez fermé ([Avant d’en connecter un](ai-agent.md#before-you-connect-one)).
- **L’agent est un raccourci, pas une nécessité.** Tout ce qui suit peut se faire dans la fenêtre de Sioul ; l’agent vous épargne le tri et la saisie.

## La mise en place, une fois {#set-it-up}

1. **La base** : une adresse de courriel, votre agenda et vos tâches, sur votre ordinateur ([Pour commencer](getting-started.md)). Un agent se connecte à Sioul sur un ordinateur ; votre téléphone montre ensuite ce qu’il a écrit, une fois que vous [partagez entre vos appareils](second-device.md).
2. **Vos heures** : quand vous travaillez, et un temps pour vos propres démarches. Les étapes de vos démarches viennent alors à leurs heures, et en dehors, rien d’elles ne vous presse. Vous pouvez demander à l’agent de les régler : « Réglez mes heures de démarches le mardi et le jeudi, de 17:00 à 18:00. » Il dit d’abord le changement, et la fenêtre le montre avec **Annuler**. [Les heures](hours.md)
3. **Connectez un agent** : Claude Code ou Claude Desktop, avec `sioul mcp` ([Le connecter](ai-agent.md#connecting)). Lisez ensuite **Paramètres ▸ Agents d’IA** : ce qui n’est dans aucun projet est ouvert aux agents tant que vous ne le fermez pas ([Choisir ce qu’un agent voit](ai-agent.md#choosing-what-an-agent-sees)).
4. **Quelques projets**, créés dans la fenêtre : **Nouveau ▾ ▸ Un projet**, un nom chacun (« Logement », « Impôts 2026 », « La voiture »). Un agent ne peut pas créer de projet ; il remplit ceux que vous avez créés. Un nouveau projet est ouvert aux agents, sauf si vous éteignez son interrupteur dans son formulaire. Trois ou quatre suffisent ; une tâche sans projet convient aussi. [Créer un projet](projects.md#making-a-project)
5. **Où vont les tâches de l’agent** : ⚙ des tâches ▸ **Les nouvelles tâches vont dans**, la liste où vont les nouvelles tâches des agents d’IA, comme les vôtres. [Une nouvelle tâche](tasks.md#a-new-task)
6. **Comment est aujourd’hui**, chaque matin si vous voulez : **Clair**, **Brume** ou **Brouillard**, en haut de la page Tâches. Personne d’autre ne le sait ; une journée de brume ou de brouillard en tient moins, et le brouillard ne montre que de petites étapes. [Comment est aujourd’hui ?](tasks.md#how-is-today)

## Videz votre tête {#empty-your-head}

Dites-le comme cela vient. Des mots comme ceux-ci marchent, tapés dans l’agent :

> « Je vais vider ma tête dans Sioul. Triez d’abord : dites-moi ce que vous écririez en tâches, ce que vous écririez en rendez-vous, et dans lequel de mes projets, et demandez-moi quand vous ne savez pas. Écrivez-le une fois que j’ai dit oui. Voilà : la déclaration d’impôts avant le 30 juin, je crois que l’avis de l’an dernier est dans un tiroir ; le dentiste pour le plombage mardi à 10:30 ; rappeler l’assurance pour la voiture ; l’anniversaire de ma sœur le 20, un cadeau ; le passeport expire au printemps ; et le propriétaire a écrit au sujet du radiateur, je n’ai pas répondu. »

Ce que l’agent fait alors, avec les outils de Sioul :

- **Il regarde avant d’écrire** : à quoi sert maintenant (`now`), vos projets (`list_projects`) et les tâches que vous avez (`list_tasks`, `find`), pour que rien ne soit écrit deux fois.
- **Il trie.** Une chose à faire devient une tâche (`add_task`) ; une chose quelque part à une heure fixée, un rendez-vous (`add_event`). Les tâches peuvent aussi avoir une heure : quand il ne sait pas ce que vous voulez dire, les outils de Sioul lui disent de vous le demander. Une date que vous avez dite devient la date demandée ; une heure, une adresse ou un prix que vous n’avez pas dits sont laissés de côté, jamais devinés.
- **Il coupe les grosses en étapes de quelques minutes**, une action chacune, commençant par un verbe, dans l’ordre où elles viennent (`add_steps`) : « Ouvrir le tiroir et trouver l’avis de l’an dernier », « Se connecter au site des impôts », « Vérifier les montants qu’il remplit ». Une étape sans estimation compte cinq minutes.
- **Il lie les choses entre elles** : une tâche attend celle d’avant ; une tâche qui prépare un rendez-vous lui est liée (`attach_to_event`), pour que sa date suive le rendez-vous ; le message du propriétaire est lié à sa tâche (`search_mail`, `link`), pour que l’un ouvre l’autre.
- **Il écrit ce qu’il faut emporter ou vérifier en liste à cocher** (`set_checklist`) sur la tâche qui prépare un rendez-vous, et la fiche du rendez-vous la range sous **À emporter** : « À emporter : carte de mutuelle », pour le dentiste. [Un rendez-vous et ce qui y mène](going-further.md#an-appointment-and-its-steps)
- **Il range chacune dans le projet auquel elle appartient**, parmi ceux que vous avez créés.

Chaque chose écrite est dite une fois dans la ligne d’état de Sioul, avec **Annuler**. La prochaine synchronisation envoie tâches et rendez-vous à votre propre serveur d’agenda, comme tout ce qui est fait dans la fenêtre. [Ce qu’un agent peut préparer](ai-agent.md#what-an-agent-can-prepare)

Puis demandez : **« Quelle est ma prochaine étape ? »** L’agent lit la même réponse que **Maintenant** (`list_tasks`, vue `now`) : une étape, pourquoi elle vient maintenant, et celle d’après. Le soir, il peut dire que vos démarches attendent leurs propres heures, et il a raison.

D’autres mots qui marchent, n’importe quel jour :

- « Où en suis-je de mon projet Logement ? » (sa page : les tâches ouvertes, et tout ce qui y est daté sur une seule ligne de temps).
- « À quoi ressemble ma semaine ? » (vos rendez-vous, et les étapes que le plan donne à chaque jour).
- « La déclaration d’impôts est trop grosse : coupez-la en étapes de cinq minutes. »
- « Préparez une courte réponse au propriétaire, pour dire qu’une visite jeudi après-midi me convient. Ne l’envoyez pas. » (elle attend dans les Brouillons ; vous la lisez, et l’envoyez depuis la fenêtre).

## Une prochaine étape {#one-next-step}

**Maintenant**, sur la page Tâches, montre une étape, pourquoi elle vient maintenant (« Sa date est le 30 juin : encore trois semaines. », « Elle libère deux autres étapes. »), et celle d’après. Quand plusieurs étapes se valent, Sioul en choisit une et le dit : il ne vous laisse pas un choix à faire. [Maintenant](tasks.md#now)

- **Commencer** propose d’abord **Juste deux minutes**, puis 15, 25 ou 45 minutes, ou **Sans fin fixée**. S’arrêter après deux minutes compte.
- **Qu’est-ce qui rend cela difficile ?** a cinq réponses (*Je ne sais pas par où commencer*, *C’est trop gros*, *Cela me pèse*, *C’est ennuyeux*, *Pas d’énergie aujourd’hui*), chacune avec une aide : les détails ouverts, une étape ajoutée, deux minutes proposées, une journée plus légère. [Qu’est-ce qui rend cela difficile ?](tasks.md#what-makes-it-hard)
- **Pas maintenant** remet l’étape à demain, sans discuter.
- **Fait** dit ce que cela a libéré : « Fait. Cela libère : Se connecter au site des impôts. »
- S’arrêter propose une ligne, **La prochaine fois, commencer par…**, montrée quand la tâche revient. [Commencer, et s’arrêter](tasks.md#starting-and-stopping)

Rien n’est en retard. Une date demandée se dit en temps restant, jamais en rouge ; un jour pour commencer qui est passé ne dit rien ; aucune série, aucun score, aucun compte de ce qui a été remis. **Faites cette semaine**, replié sous Maintenant, montre ce qui a été fait. [Rien n’est en retard](tasks.md#nothing-is-overdue)

## Le temps que l’on voit {#time-you-can-see}

- **La journée** pose aujourd’hui : vos heures selon ce à quoi elles servent, vos rendez-vous à leurs heures, vos repas, et les étapes du plan placées dans les heures qui leur sont réservées, avec une ligne là où est maintenant et un peu de temps **Gardé libre, si des étapes prennent plus longtemps**. C’est une mise en page à regarder, jamais un horaire à tenir. [La journée](tasks.md#the-day)
- **La fenêtre de concentration**, pendant qu’une étape court : un disque qui se vide d’une couleur neutre, sans tic-tac et sans son. Deux minutes avant la fin : « Encore deux minutes : le moment de trouver où s’arrêter. » [Commencer, et s’arrêter](tasks.md#starting-and-stopping)
- **Tableau** montre où en sont les choses : *Libres de commencer*, *Commencées*, *En attente* (chaque carte dit de quoi) et *Faites*. **Gantt** montre les tâches d’un projet sur leurs jours, avec les dates demandées. [Liste, Tableau, Gantt](tasks.md#list-board-timeline)
- **Le plan** place chaque étape sur le premier jour qui a de la place, après ce qu’elle attend, autour de vos rendez-vous, de vos repas et de votre repos, et apprend combien de temps vos tâches prennent vraiment face à votre première estimation, les tâches récentes comptant le plus, sans jamais dire « en retard ». [Le plan](tasks.md#the-plan), [Comment le plan apprend](time.md#how-the-plan-learns-from-your-time)
- **Routines** : une suite que vous parcourez souvent (commencer votre heure de démarches, vous préparer à sortir), écrite une fois avec ses minutes, puis jouée une étape à la fois, la suivante dite avant qu’elle vienne. **Le créneau des démarches** est une routine faite de ce qui est là maintenant. [Routines](tasks.md#routines)

## Une journée avec Sioul {#a-day-with-sioul}

Yanis, une personne inventée, travaille chez soi dans la ville inventée d’Exempleville. Heures de travail de 09:00 à 17:00 ; démarches de 17:00 à 18:00 le mardi et le jeudi.

- **08:40**, lundi, à l’ordinateur. Yanis vide sa tête auprès de l’agent : dix choses, sans ordre. L’agent pose une question : « La banque, c’est un appel à passer, ou un rendez-vous à l’agence ? » Il montre son tri ; Yanis dit oui. Huit tâches, deux rendez-vous, trois tâches coupées en étapes ; la ligne d’état dit chacune, avec **Annuler**. La tête de Yanis en contient moins, et rien n’est encore décidé sur le moment de faire quoi que ce soit.
- **09:00–17:00**, le travail. Rien des démarches ne remonte : leurs étapes attendent leurs heures.
- **Mardi, 10:30.** Le dentiste. Sa fiche range « À emporter : carte de mutuelle », cochée à l’accueil.
- **Mardi, 17:00**, l’heure des démarches. **Maintenant** : « Ouvrir le tiroir et trouver l’avis de l’an dernier », environ cinq minutes, « Sa date est le 30 juin : encore trois semaines. » **Commencer ▸ Juste deux minutes** ; le disque se vide ; Yanis continue. **Fait** : « Cela libère : Se connecter au site des impôts. »
- **17:20.** L’étape suivante semble trop grosse : **Qu’est-ce qui rend cela difficile ? ▸ C’est trop gros** ajoute une étape avant elle.
- **17:58.** « Encore deux minutes : le moment de trouver où s’arrêter. » **La prochaine fois, commencer par…** : « les montants de la page 2 ».
- **18:00.** L’heure des démarches se termine ; ce qui reste garde sa place dans le plan. Rien ne dit ce qui n’a pas été fait.
- **Jeudi, 17:00.** Maintenant s’ouvre sur les montants de la page 2, avec la ligne de mardi au-dessus.

## Ce que Sioul ne fera pas pour vous {#what-sioul-will-not-do}

- Vous diagnostiquer, vous traiter ou vous coacher, ni vous demander si vous avez un TDAH.
- Compter ce que vous n’avez pas fait : aucune série, aucun score, aucun « en retard », rien en rouge.
- Envoyer des courriels ou des SMS, payer, signer ou émettre quoi que ce soit : un agent prépare un brouillon, et vous envoyez depuis la fenêtre.
- Laisser un agent deviner une heure, une adresse ou un prix, ou décider seul si une chose est un rendez-vous.
- Laisser un agent créer un projet, ou lire ou écrire dans un projet que vous gardez fermé.
- Observer ce que vous faites pour deviner votre état : **Clair**, **Brume** ou **Brouillard**, c’est à vous de le dire.

## Pas encore là {#not-there-yet}

- **Un agent sur un téléphone ou une tablette** : les agents se connectent à Sioul sur un ordinateur seulement.
- **Un projet créé par un agent** : vous créez les projets dans la fenêtre.
- **Une compagnie dans Sioul**, qui vous tient compagnie pendant une séance de démarches. [Pas encore là](ai-agent.md#not-there-yet)
- **Essayé avec des personnes avec un TDAH** : la recherche soutient la conception, pas encore son résultat ; aucun essai n’a été mené avec les personnes à qui elle est destinée.

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

- **Hors de la tête, au moment de faire.** Pour le TDAH, l’aide a sa place là où le travail se fait : le temps, la mémoire et la motivation tenus au-dehors (Barkley 2012). La recommandation du NICE compte l’organisation, la gestion du temps et la motivation parmi ce que le TDAH touche, et nomme parmi ses premières étapes des changements autour de la personne, choisis pour elle, avec pour exemple de « renforcer les demandes orales par des instructions écrites » (NICE NG87, 2018, mise à jour en 2026). Ce que vous dites devient donc des choses écrites, avec une place et une date.
- **Tout noter, puis couper petit.** Le CHADD, l’association américaine des personnes avec un TDAH et de leurs familles, conseille une liste où « noter chaque tâche ou projet qui vient à l’esprit, dès qu’il vient », les grosses choses découpées « en étapes séparées », et un seul agenda « pour tout ». Découper une tâche la rend plus facile à commencer et son estimation plus juste (Kruger & Evans 2004). L’agent prend donc tout le fouillis, et le coupe en étapes de quelques minutes.
- **Une IA pour trier, une personne pour vérifier.** Dans des communautés neurodivergentes en ligne, des personnes avec un TDAH utilisaient des robots conversationnels pour organiser le fil de leurs pensées, établir des priorités et découper des tâches en plus petites étapes ; leur principale crainte était les informations fausses (Carik et al. 2025). L’agent demande donc quand il ne sait pas, ne devine rien, et chaque changement qu’il fait se montre dans la fenêtre avec **Annuler**.
- **Une étape, choisie, avec sa raison.** Trop d’options pèsent quand choisir est difficile (Chernev, Böckenholt & Goodman 2015) ; une étape proche et concrète aide à commencer (Gollwitzer & Sheeran 2006). **Maintenant** choisit donc.
- **Aucune critique.** Les adultes avec un TDAH rencontrent plus de critiques, et moins de bienveillance envers soi va avec une moins bonne santé mentale (Beaton, Sirois & Milne 2022). Rien n’est donc en retard, et rien ne compte ce qui n’a pas été fait.
- **Le temps rendu visible, sans horloge qui fait tic-tac.** Des minuteurs visuels et des emplois du temps de la journée, enseignés ensemble, ont aidé des enfants avec un TDAH à gérer le temps dans un essai randomisé (Wennberg et al. 2018).
- **Les mots de cette page.** La plupart des adultes avec un TDAH d’une enquête britannique préféraient « person with ADHD » (personne avec un TDAH) à un terme qui met l’identité d’abord (Cooper et al. 2026) ; cette page dit donc « personnes avec un TDAH ».

Aucune étude n’a testé un agent qui change le fouillis de pensées d’une personne en tâches d’un agenda, ni Sioul lui-même : le passage de ces constats à la conception est celui de Sioul. Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 6, 14, 15, 18, 20, 29, 95 et 96.
