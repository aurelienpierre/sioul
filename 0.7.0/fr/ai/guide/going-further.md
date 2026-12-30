
# Aller plus loin {#going-further}

Quatre parties de Sioul pour une fois sa base en place ([Bien démarrer](getting-started.md)) : les courriels qui peuvent attendre, les étiquettes avec lesquelles Sioul range les choses, les tâches qui s’attendent, et les démarches que vous faites pour d’autres. Chaque partie se lit seule : lisez celle qu’il vous faut.

Aucune n’est à mettre en place, et aucune ne demande d’entretien. Ce que Sioul devine compte tant que vous ne le corrigez pas, et rien ne vous demande de relire son travail.

## Les courriels qui peuvent attendre {#mail-that-can-wait}

Trois outils décident de ce que font vos courriels avant que vous les voyiez. Ils répondent à des questions différentes.

| Outil | La question à laquelle il répond | Où il se trouve |
|---|---|---|
| Vos listes | Qui est-ce, et peut-on me joindre maintenant ? | **Contacts**, et **Paramètres ▸ Ce qui vous joint** |
| Votre filtre à indésirables | Le courriel de cet inconnu peut-il attendre ? | le ⚙ de la page Courriels, **Votre filtre à indésirables** |
| Les filtres | Que doit-il toujours arriver aux courriels comme celui-ci ? | le ⚙ de la page Courriels, **Filtres** |

### Votre filtre à indésirables {#your-own-spam-filter}

La plupart des filtres à indésirables gardent une boîte de réception propre. Celui de Sioul décide de ce qui peut attendre. Il apprend de vos propres courriels, sur chacun de vos appareils : de vos dossiers d’indésirables, et de chaque courriel que vous dites indésirable ou non. Sioul n’envoie vos courriels à aucun service de filtrage.

**Il ne juge que les courriels des inconnus.** Il ne touche jamais au courriel d’une personne que vous connaissez, à un code ou à un lien que vous avez demandé, au courriel d’un projet, ni à ce que vous vous envoyez.

**Entraînez-le une fois.** Dans le ⚙ de la page Courriels, sous **Votre filtre à indésirables**, **Entraîner maintenant** nomme les adresses dont il apprend, télécharge ce qu’il faut à l’apprentissage, puis apprend. La première fois est longue, et Sioul reste utilisable pendant ce temps. Ensuite il apprend de lui-même, une fois par semaine, pendant que l’appareil charge et que personne ne s’en sert (**Apprendre ici, une fois par semaine, pendant que cet appareil charge et reste inactif**) : un ordinateur pendant que Sioul y tourne, un téléphone ou une tablette tant qu’il partage avec vos autres appareils et reste à jour en arrière-plan. Chaque appareil juge lui-même les courriels qu’il relève, et ne donne sa table qu’à un appareil à vous qui n’apprend pas.

**Choisissez ce qu’il fait.** Il trouve le courriel d’un inconnu **probablement indésirable** (à partir de 95 %), **peut-être indésirable** (à partir de 50 %) ou **probablement pas indésirable**. Pour chaque avis, vous choisissez l’une de trois choses :

- **Déplacer dans les indésirables** : le courriel va dans le dossier des indésirables de son adresse, sur le serveur, où vos autres applications de courriel le voient aussi ;
- **Signaler seulement** : il reste où il est, marqué ;
- **Ne rien faire**.

Tant que vous n’avez pas choisi, il signale ce qui est probablement ou peut-être indésirable, et ne déplace rien. Deux curseurs, **Indésirable à partir de** et **Peut-être indésirable à partir de**, règlent à quel point il doit être sûr.

**Regardez quand vous avez le temps.** Ce qu’il a signalé ou déplacé attend sous le Porche, dans **Indésirables** : replié, sans compteur, jamais notifié. Rien n’y demande votre temps. Vous n’intervenez que lorsqu’il se trompe : **Légitime**, dans le menu d’un courriel (⋮), le remet à sa place pour de bon et instruit le filtre, et **Indésirable** le confirme. Ce que vous dites sur un appareil, les autres le savent.

<figure markdown="span">
  [![Le Porche, plus bas : à gauche, un dernier courriel de quelqu’un que vous connaissez, puis Sites, Argent et Courrier papier, chacun avec un courriel et son bouton (Ouvrir, Ouvrir dans Budgets, Voir le scan), « Rangé : infolettres et notifications », repliée, et « Nouveaux expéditeurs, en attente… » avec un courriel ; puis Indésirables, ouverte, sans compte : trois courriels d’inconnus sans bouton, chacun avec son seul ⋮, « Tirages au sort winners.e… » (« Vous êtes le gagnant du mois ») et « Service des gains » (« Félicitations ! Vous avez gagné une croisière »), leur objet barré, et entre eux « Bonnes affaires impression » (« Cartes de visite, cette semaine seulement »), dans son encre pleine ; sous eux, Usurpations, repliée, et Terminé pour l’instant. Le premier est ouvert à droite, sous son titre « Vous êtes le gagnant du mois » : sur la ligne de l’expéditeur, « Tirages au sort winners.exampl », un bouclier vide, l’état « Indésirable » et le jour de son arrivée ; puis un bandeau encadré, « Ce courriel emprunte le nom example. », qui dit que son nom dit example mais qu’il vient de prize-draws.test, qu’example écrit depuis example.invalid, et « Sioul l’a mis de côté ; rien n’a été supprimé. » ; puis son texte, un bon de 500 EUR à réclamer derrière un lien. Au-dessus, Répondre, Transférer, Archiver et ⋮ ; en dessous, Ajouter, Lier à…, Liens et Supprimer.](../assets/screens/fr/porch-spam.png){ loading=lazy }](../assets/screens/fr/porch-spam.png "Ouvrir l’image en grand")
  <figcaption>Ce que votre propre filtre a signalé ou déplacé.</figcaption>
</figure>

La suite : [Les indésirables, et votre propre filtre](porch.md#spam-and-your-own-filter) · [Ses réglages](mail.md#your-own-spam-filter)

### Les filtres {#filters}

Un filtre est une règle que vous écrivez pour les courriels qui arrivent : **Si** ceci, **Alors** cela. Dans le ⚙ de la page Courriels, sous **Filtres**, **Ajouter un filtre** en ouvre un sur place.

- **Une condition** lit l’expéditeur, les destinataires, l’objet, le texte, une pièce jointe, qui est l’expéditeur pour vous, si c’est une infolettre, le jour ou l’heure d’arrivée, ou la taille. Avec plusieurs conditions, vous choisissez si **toutes les conditions sont vraies** ou si **l’une d’elles est vraie**.
- **Une action** déplace le courriel dans un dossier, l’archive, le marque comme indésirable, le signale, le marque comme lu, le met à la corbeille, ou lui ajoute un mot-clé. Les filtres ne transfèrent ni ne répondent jamais.
- **Une phrase** redit le filtre pendant que vous le construisez, et **L’essayer sur les boîtes de réception** compte ce qu’il prendrait maintenant.

Les filtres agissent sur le serveur, une fois, sur celui de vos appareils qui relève le courriel le premier, et ils voyagent vers vos autres appareils avec vos paramètres. Ils ne touchent jamais à un code que vous avez demandé, à un courriel que le Porche a mis de côté, ni à ce que votre filtre à indésirables a retenu. **Les appliquer aux boîtes de réception…** les applique à ce qui s’y trouve déjà, après avoir dit ce qui changerait.

Une recherche peut devenir un filtre : **En faire un filtre…**, à côté du bouton qui efface la recherche.

La suite : [Filtres](mail.md#filters)

## Les étiquettes : comment Sioul range les choses {#labels}

Sioul n’a pas une seule « étiquette » pour tout. Il utilise quelques types d’étiquettes, et chacun répond à une question. Savoir lequel est lequel explique où une chose s’affiche, et quand.

| Étiquette | Ce qui la porte | La question à laquelle elle répond | Ce qu’elle change |
|---|---|---|---|
| **Pour** : travail, démarches, loisirs | une adresse de courriel, un agenda, un budget, un site, une tâche | Est-ce le moment pour cela ? | quand la chose se présente : le travail aux heures de travail, les démarches aux heures de démarches |
| **Liste** : sûrs, vos contacts, restreints, bloqués | une personne | Peut-elle me joindre maintenant ? | quand ses courriels, ses appels et ses messages vous parviennent |
| **Thème** | un courriel, ou un expéditeur | De quelle partie de la vie s’agit-il ? | rien ne bouge : un mot sur la ligne, et un filtre |
| **Catégorie** | un contact | Dans quel groupe est cette personne ? | un filtre ; une liste peut la suivre |
| **Étiquette** et **Type** | une tâche | De quoi s’agit-il, et quelle sorte d’acte est-ce ? | un filtre (« le prochain appel ») ; ce à quoi sert la tâche peut suivre ses étiquettes |
| **Projet** | des courriels, des tâches, des événements, des notes, du temps | De quelle affaire, qui a une fin, cela fait-il partie ? | tout ce qui la concerne se rassemble sur une page |

### Les thèmes sur vos courriels {#topics}

Un thème est un mot discret sur un courriel, comme Santé, Impôts ou Chorale. C’est une façon de regarder vos courriels, jamais un dossier : rien ne bouge, une conversation reste entière, et un mot faux ne coûte rien. Un courriel a un thème au plus.

- **Pour commencer**, Sioul connaît quelques thèmes (Banque, Impôts, Santé, Téléphone et internet…) par les expéditeurs qu’il peut prouver. Ceux qui trouvent cinq courriels ou plus commencent d’eux-mêmes, ce qui est dit une fois sous le Porche ; les autres attendent dans le ⚙ de la page Courriels, sous **Thèmes**.
- **Pour en donner un vous-même** : dans le lecteur, le petit bouton en forme d’étiquette au bout de la ligne du thème (**Choisir un thème** quand il n’y en a pas) ; **Thème…** dans le menu d’un courriel, ou au-dessus d’une sélection. **Nouveau thème…** en crée un et le donne d’un seul geste.
- **Pour instruire un expéditeur** : **Toujours <thème> pour cet expéditeur**, ou **Jamais…**, dans le même menu.
- **Pour regarder par thème** : le filtre par thème, à côté du filtre par domaine, montre les courriels des thèmes que vous cochez, un message dans l’un quelconque d’entre eux.

Derrière cela, un petit modèle apprend vos thèmes sur chaque appareil, une fois par semaine, avec le filtre à indésirables. Il apprend un thème une fois que ce thème a 20 courriels de 3 expéditeurs, ou 50 d’un seul, comme un organisme ; en dessous, vos mots et les règles de Sioul le rangent. Il est fait pour ne rien déplacer sous vos yeux : une nouvelle version ne remplace celle en usage que si elle ne fait pas moins bien sur vos courriels les plus récents et change moins de 2 % des thèmes déjà affichés, et un doute ne s’affiche que sous le filtre de son thème, en « Peut-être ». Sur un ordinateur, **Groupes remarqués par Sioul** rassemble les courriels qu’aucun thème ne nomme encore, et **Le nommer** donne un thème à tout le groupe.

La suite : [Les thèmes](mail.md#topics)

### Étiquettes, types et projets sur les tâches {#tags-kinds-and-projects}

- **Dans la ligne d’une étape** : `#impôts` donne un projet ou une étiquette ; `@appel`, `@écrire`, `@enligne`, `@dehors`, `@lire`, `@réfléchir` ou `@faire` donne le type. Un premier mot qui le dit clairement donne aussi le type : « Appeler… » est un appel.
- **Les filtres en haut de la page Tâches**, **Domaine**, **Catégorie**, **Projet** et **Listes**, et le type sous **Plus de critères…**, limitent chaque vue à ce que vous choisissez. Le plan reste entier : un appel qui attend un message attend toujours.
- **À quoi sert une tâche** suit ses étiquettes et son projet. Dans le ⚙ des Tâches, **Ce qui est du travail** et **Ce qui est à vous** nomment les catégories qui le disent. Une tâche de travail attend alors vos heures de travail dans **Maintenant**.

Les étiquettes d’une tâche sont ses catégories : elles sont écrites dans la tâche elle-même, sur votre serveur d’agenda, où vos autres applications les lisent comme des catégories.

### Les catégories sur les contacts {#categories-on-contacts}

Les catégories sont les groupes que votre carnet d’adresses a déjà : « Famille », « Amis », « Voisins ». Elles sont enregistrées dans la fiche elle-même : votre téléphone et vos autres logiciels les voient. Une liste peut en nommer une (**Paramètres ▸ Ce qui vous joint**, sous **Qui est dans quel cercle**, **Groupes**) : ses personnes vous joignent alors comme cette liste le dit. Rien ne va sur une liste de soi-même, la famille et les amis non plus. Dans un carnet d’adresses où quelqu’un d’autre peut écrire, les groupes ne décident rien tant que vous ne les avez pas activés pour ce carnet, dans le ⚙ des Contacts sous **Carnets d’adresses**.

### Un projet, ou un thème ? {#a-project-or-a-topic}

Un projet est une chose à achever : une déclaration d’impôts, un bail, le travail pour un client. Ses courriels lui arrivent d’eux-mêmes, et il pose ses tâches, ses événements et ses notes sur une seule ligne de temps. Un thème est une partie durable de la vie. Les deux sont indépendants.

La suite : [Les projets](projects.md) · [Les heures](hours.md#what-each-thing-is-for)

## Les tâches qui s’attendent {#tasks-that-wait-for-each-other}

Un plan écrit en liste est un mur. Sioul demande ce que la liste laisse de côté : ce qui vient avant quoi. De là il trouve la seule étape suivante, et il peut montrer le même plan de cinq façons.

### Les étapes {#steps}

Une tâche plus grande porte ses étapes, dans l’ordre que vous leur donnez. Ouvrez la tâche, choisissez **Modifier**, et tapez une étape dans « Une étape, en une ligne ». Faites glisser une étape par sa poignée ⠿ pour la déplacer, ou utilisez **Monter** et **Descendre** dans son menu.

La première étape que vous pouvez faire maintenant est l’étape suivante. L’ordre ne vous enferme jamais : vous pouvez cocher une étape plus lointaine d’abord, et rien ne dit qu’elle n’était pas à son tour.

Le menu d’une étape propose aussi **Découper cette étape**, pour lui donner ses propres étapes, et **En faire une tâche à part**. Le menu d’une tâche propose **En faire une étape de…**.

### Les attentes {#waits}

Une attente dit qu’une tâche ne peut pas commencer avant qu’une autre soit faite. Dans le formulaire d’une tâche, **Attend…** trouve l’autre tâche par son titre. **Puis attendre** ajoute un délai après elle, de quelques minutes à des mois : « la réponse arrive sous deux semaines ». Sa fenêtre dit aussi le plus long que l’attente peut durer (« au plus 45 minutes » pour le four ; laissé à 0, l’attente peut s’étirer) et ce qui se passe à sa fin : **Me prévenir**, **Sonner** ou **Ne rien dire**.

Une tâche qui attend n’est jamais l’étape suivante. Quand ce qu’elle attendait est fait, la ligne d’état le dit : « Fait. Cela libère : Envoyer la lettre recommandée. » Des tâches qui s’attendent en boucle sont dites calmement, par leur nom.

### Un rendez-vous et ce qui y mène {#an-appointment-and-its-steps}

Une tâche peut préparer un rendez-vous. Sur la carte d’un événement, **+ ▸ À faire avant** trouve une tâche ouverte ou en crée une ; sur la carte d’une tâche, **+ ▸ Libère autre chose** trouve l’événement par son titre.

- **Sa date suit le rendez-vous** : la date demandée de la tâche devient le moment où le rendez-vous commence, et bouge avec lui.
- **Le jour même**, ses étapes sont posées l’une après l’autre, pour que la dernière finisse quand vous partez. La carte du rendez-vous les liste sous **Avant**, et ce qu’il faut emporter sous **À emporter**.
- **Une étape peut venir Après le rendez-vous** : elle est posée une fois que vous êtes de retour.
- **Une tâche seule** peut aussi venir avant une date d’un événement : la carte de l’événement la liste sous **À faire avant**.

### Y aller, et en revenir {#getting-there-and-back}

**Avant** et **Après**, sur un événement ou sur une tâche, gardent le temps de se préparer, d’y aller et d’en revenir, de 5 minutes à 2 heures chacun. Le plan garde ce temps libre, et ne le compte jamais comme une pause.

Quand le chemin a ses propres parties, un bus, puis la marche depuis l’arrêt, ajoutez-les comme des trajets : **Trajet**, dans le **+** de la carte du rendez-vous. Son éditeur dit dans quel sens il va : **Y aller** le place avant le rendez-vous, **En revenir** après, et **Aller et retour** fait les deux. Un bus ou un train est marqué comme venant d’un horaire.

- **Un trajet est un événement à part**, dans l’agenda du rendez-vous : l’agenda de votre téléphone le montre aussi.
- **Il bouge avec le rendez-vous.** Changez l’heure du rendez-vous, et ses trajets bougent d’autant, sous le même **Annuler**. Un bus déplacé ainsi est dit « horaire non vérifié » jusqu’à ce que vous régliez son heure vous-même.
- **« Partir à »** est alors le début du premier trajet. Un seul rappel vient pour toute la sortie : « Partir dans 15 minutes pour Médecin (14:00) », puis le bus, et ce qu’il faut emporter.
- **La carte** dit **Y aller**, les trajets d’avant, et **Au retour**, les trajets d’après, puis les étapes qui suivent.

### Fixée à une heure {#pinned-to-a-time}

Le plan place vos tâches lui-même, et n’y écrit aucune heure. Quand une étape doit se faire à une heure précise, **Faire à…**, dans ses détails, la fixe : un créneau va dans votre agenda, et le plan dispose tout le reste autour. Faire glisser une étape dans **La journée** fait de même.

**Laisser le plan la placer** retire le créneau. Quand le créneau passe et que la tâche n’est pas faite, le plan la place de nouveau : rien n’est dit, et rien n’est compté.

### Cinq vues d’un même plan {#five-views-of-one-plan}

| Vue | Ce qu’elle montre | À quoi elle sert |
|---|---|---|
| **Maintenant** | une étape, pourquoi elle vient maintenant, et celle d’après | à faire |
| **La journée** | les heures d’aujourd’hui, avec vos événements, vos repas, et les étapes qui y sont placées | à voir si aujourd’hui tient |
| **Liste** | chaque tâche ouverte dans l’ordre du plan, **Par projet** ou **Par liste** ; une tâche qui a des étapes est une ligne qui se déplie | à trouver et à changer |
| **Tableau** | quatre colonnes, comme sur un tableau Kanban : *Libres de commencer*, *Commencées*, *En attente*, *Faites* | à voir ce qui est bloqué, et par quoi |
| **Gantt** | chaque tâche ouverte sur ses jours, la date demandée en petit losange, les jours sans place grisés | à voir si une date tiendra |

<figure markdown="span">
  [![La Liste : les onglets Maintenant, La journée, Routines, Liste (choisi), Tableau et Gantt, avec ⋮ ; puis Chercher et Filtres. Les tâches groupées par projet, chacune avec son rond à cocher, l’icône de sa catégorie et un point de couleur à droite : Médiathèque des Fougères — site web, sa tâche plus grosse « Fougères : maquette de la page d’accueil » repliée sur une ligne avec › et « prochaine étape : Esquisser deux mises en page pour l’accueil » dessous, puis « Facturer la médiathèque pour l’étape maquette » (sa date et les jours qui restent, « Environ 15 minutes · Attend : Envoyer la maquette à Iris ») et « Fougères : page des horaires » ; Impôt sur le revenu 2026, trois tâches, « Lire l’avis d’impôt 2026 » (« encore deux semaines · Environ 20 minutes ») d’abord ; puis Sans projet, à partir de « Réserver la salle d’escalade pour samedi » (« encore trois jours · Environ 5 minutes »).](../assets/screens/fr/tasks-list.png){ loading=lazy }](../assets/screens/fr/tasks-list.png "Ouvrir l’image en grand")
  <figcaption>La liste, par projet.</figcaption>
</figure>

Sur le Tableau, les cartes se déplacent par glisser-déposer. « En attente » est décidé par ce que chaque tâche attend, et chaque carte dit quoi. Au-delà de trois tâches commencées, une ligne demande : « En finir ou en garer une ? »

Les boutons **Tableau**, **Liste** et **Gantt** d’un projet ouvrent les mêmes vues, limitées à ce projet. Vos heures ne façonnent que **Maintenant** : Liste, Tableau et Gantt montrent toutes les tâches, quelle que soit l’heure.

### Ce que voient vos autres applications {#what-your-other-apps-see}

Les étapes, les attentes et les types sont écrits dans vos tâches elles-mêmes, sur votre serveur d’agenda. Les étapes sont écrites comme le dit le standard : les applications de tâches qui connaissent les étapes montrent les vôtres dans votre ordre (Nextcloud Tasks, Tasks.org). Les attentes et les types sont écrits dans des lignes propres à Sioul, avec les mots du standard : les autres applications ne les montrent pas, et les gardent tant qu’elles enregistrent une tâche sans perdre ce qu’elles ne connaissent pas. [Fonctionne avec](compatibility.md#other-apps-on-the-same-accounts) dit quelle application garde quoi. Une liste sur Google Tasks garde moins, et Sioul grise ce que Google ne garderait pas.

La suite : [Les tâches](tasks.md) · [Le temps autour d’un événement](agenda.md#time-around-an-event)

## Vos proches : les démarches faites pour d’autres {#your-people}

Les démarches se font aussi pour d’autres : un enfant, un parent que vous aidez, un ou une partenaire. Sioul donne une page à chacun, et donne à chaque événement d’un enfant un adulte qui s’en charge.

### Une personne n’est pas un contact {#a-person-is-not-a-contact}

Un contact est une fiche pour joindre quelqu’un. Une personne est celle pour qui sont vos papiers, vos agendas et vos budgets. Un bébé est une personne sans fiche ; quelqu’un qui a une fiche personnelle et une fiche professionnelle est une personne avec deux fiches.

**Proches** est une rangée de noms en tête de la page **Contacts** : vous d’abord, puis les personnes pour qui vous faites des démarches, et, après un petit espace, l’autre parent d’un enfant.

- **Ajouter une personne**, au bout de la rangée, en ajoute une.
- **C’est une personne de vos proches…**, sur la fiche d’un contact, lie cette fiche à l’une d’elles.
- **Sioul en crée certaines de lui-même**, d’après ce que vos agendas et vos papiers nommaient déjà : l’agenda d’un enfant, le titulaire d’un papier. Le Porche dit une fois qui il a créé, et d’après quoi. Une personne fausse se change sur sa page.

**La page d’une personne** est sa fiche : son nom, qui elle est pour vous, ses détails, puis ce qui est à elle.

| Sur la page | Ce qu’elle montre | Comment une chose devient la sienne |
|---|---|---|
| **Papiers** | ses papiers, chacun avec où il en est | **Pour**, sur la carte d’un papier |
| **Agendas** | ses agendas ; pour un enfant, avec **Qui fait quoi** | **À qui il est**, dans le ⚙ de l’Agenda |
| **Contacts** | les fiches qui sont elle | **Lier un contact…** |
| **Lettres** | les lettres papier qui lui sont adressées | **Pour…**, sur une lettre |
| **Argent** | les budgets et les sites que vous tenez pour elle | **Pour**, sur la carte d’un budget ; **Ouvert pour**, sur la carte d’un site |

### L’agenda d’un enfant {#a-childs-agenda}

Donnez à chaque enfant son propre agenda. Dans le ⚙ de l’Agenda, sous **Vos agendas**, **Nouvel agenda…** en crée un, ou bien ouvrez-en un que vous avez déjà, et dites **À qui il est** : à un enfant. Sur la même ligne, vous dites qui peut se charger de ses événements, vous et l’autre parent, et comment l’autre parent répond : par une invitation dans ses courriels, ou dans son propre Sioul.

Dès lors, chaque événement qui s’y trouve a un adulte.

- **Qui s’en charge** est dit sur la carte de l’événement : « Sam s’en charge, depuis le 3 novembre. », ou « Personne ne s’en charge encore. » Vous répondez **Moi**, l’autre parent, **Pas cette fois**, ou **Demander à Sam de s’en charger**.
- **C’est demandé une fois.** Un événement qui arrive dans l’agenda d’un enfant sans personne pour s’en charger est demandé une fois, sous la ligne de tête de l’Agenda. Sioul propose qui se charge d’habitude de ce type d’événement, sinon qui a l’enfant ce jour-là. **Plus tard** redemande une fois, à vos prochaines heures de démarches, puis plus jamais.
- **Vous vous en chargez** : il entre dans votre propre agenda, avec votre temps autour, votre rappel et vos trajets. Dans un agenda de travail, un événement de santé ou d’école dit seulement « Absence ».
- **L’autre parent s’en charge** : avec Sioul, le sien le lui demande, et l’événement n’entre dans son agenda que s’il est accepté. Sans Sioul, une invitation attend dans vos Brouillons jusqu’à ce que vous l’envoyiez.
- **Les tâches** de la liste d’un enfant, comme un manteau d’hiver, marchent de la même façon.

**Qui fait quoi**, à côté de l’agenda de chaque enfant dans **Agendas**, ouvre sa semaine : chaque événement et chaque tâche, avec qui s’en charge. Il ne compte jamais qui en a fait le plus. Sioul garde des actes (« Sam s’en est chargé le 3 novembre »), jamais un score.

À ce jour, la copie dans votre propre agenda et les invitations à l’autre parent n’ont été essayées que contre des doublures des serveurs, pas contre Google, Outlook ou Nextcloud eux-mêmes.

### À deux endroits à la fois {#two-places-at-once}

Avec plusieurs agendas, ce qui compte, c’est vous à deux endroits. Deux événements qui ont besoin de vous en même temps se tiennent côte à côte dans **Jour** et **Semaine**, et leurs cartes le disent en une phrase.

Quand le changement de quelqu’un d’autre a créé le conflit, le Porche le dit une fois, à vos prochaines heures de démarches, avec **Garder les deux**, un bouton pour déplacer le vôtre, ou, pour l’événement d’un enfant dont vous vous chargez, **Demander à Sam de s’en charger**. L’événement d’un enfant dont personne ne se charge encore n’est le conflit de personne.

### Ce qui reste privé, et ce qui se transmet {#private-and-handed-over}

- **Vos proches restent sur vos propres appareils.** Ils ne sont jamais écrits dans une fiche de contact : les autres applications et le serveur de vos contacts ne les voient jamais.
- **Chaque personne est fermée aux agents d’IA** tant que vous ne l’ouvrez pas, sur sa ligne dans **Paramètres ▸ Agents d’IA**.
- **Ce qu’un autre adulte partage de son temps reste chez vous.** Cela dit seulement « Sam est occupé·e à ce moment-là » quand vous choisissez qui se charge de l’événement d’un enfant.
- **À 16 ans et à 18 ans**, une ligne sur la page d’un enfant dit ce qui lui revient. **Ce que Sioul garde sur Léa…** fait un PDF de ses papiers, de ses agendas et de ses lettres, avec les fichiers des papiers, à lui remettre.
- **Sioul ne surveille personne.**

La suite : [Vos proches](contacts.md#household) · [Les événements des enfants](agenda.md#childrens-events) · [Plusieurs agendas](agenda.md#several-agendas)
