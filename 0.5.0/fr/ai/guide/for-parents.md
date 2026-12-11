
# Sioul pour les parents {#for-parents}

« Je porte l’administratif de mes enfants, et parfois il vit dans deux maisons. »

Sioul donne à chaque enfant une page et un agenda à lui, lit l’emploi du temps de l’école, et donne à chaque événement d’un enfant un adulte qui s’en charge, sans compter qui en a fait le plus. Cette page relie les places qui le font en une mise en place et une journée ; chaque étape finit par la page qui dit le reste.

## La mise en place, une fois {#set-it-up}

1. **Vos proches.** Sur **Contacts**, la rangée **Proches** tient vous, puis les personnes pour qui vous faites des démarches ; **Ajouter une personne** ajoute chaque enfant, et l’autre parent d’un enfant. Sioul les crée aussi d’après ce que vos agendas et vos papiers nomment déjà, et dit une fois sous le Porche qui il a créé. Une personne n’est pas un contact : un bébé est une personne sans fiche. [Vos proches](contacts.md#household)
2. **L’agenda de chaque enfant.** Agenda ⚙ ▸ **Vos agendas** ▸ **Nouvel agenda…**, et **À qui il est** : à un enfant, cet enfant. Dans ses **Détails…**, qui peut se charger de ses événements (vous, et l’autre parent avec l’adresse où vont ses invitations) et comment l’autre parent répond : par une invitation dans sa messagerie, ou dans son propre Sioul. **Qui le voit**, sur sa ligne, le partage avec l’autre parent (« Sam peut le modifier ») : il ou elle n’a pas besoin de Sioul. [Plusieurs agendas](agenda.md#several-agendas), [Vos agendas sur leurs serveurs](agenda.md#agendas-on-their-servers)
3. **L’agenda de l’autre parent**, s’il est partagé avec vous : sur sa ligne, **À qui il est** : à l’autre parent. Ses événements se montrent dans l’Agenda et sur sa page, et ne vous rappellent rien, ne comptent jamais comme votre journée ni comme votre temps occupé. [Plusieurs agendas](agenda.md#several-agendas)
4. **L’emploi du temps de l’école.** Dans l’agenda de l’enfant, ou un agenda à lui dont il est l’enfant :
    - **PRONOTE** donne son emploi du temps et son agenda (les événements de l’établissement) chacun en lien iCal, là où l’établissement le permet ; choisissez le lien, jamais le fichier, qui n’est pas mis à jour. Puis Agenda ⚙ ▸ Vos agendas ▸ **S’abonner à un agenda…**, son adresse, **À qui il est** : l’enfant. Sioul le relit toutes les trois heures sur un ordinateur. PRONOTE n’a pas encore été essayé avec une vraie adresse. [Les agendas par leur adresse](agenda.md#calendars-by-their-address)
    - **Un ENT bâti sur Skolengo** : Paramètres ▸ Extensions ▸ **Emploi du temps Skolengo (non officiel)** ▸ **Activer**, puis **Se connecter…** sur la page de l’ENT lui-même, et l’agenda où vont les événements de chaque élève : toute l’année scolaire, du 1er septembre aux vacances d’été, aussi loin que l’établissement l’a publiée (les quatre semaines à venir à chaque actualisation, le reste de l’année une fois par jour). Depuis Skolengo 0.2.0, les vacances d’un établissement français viennent aussi, du calendrier scolaire du ministère de l’Éducation nationale pour son académie : des journées entières libres dans un agenda à elles, que vous placez dans l’agenda de votre choix (celui de l’enfant, ou un autre). Un événement que l’établissement annule reste, barré et dit annulé, et compte comme du temps libre. L’extension est indépendante et non officielle : Skolengo ne la fait ni ne la prend en charge, et un changement de la plateforme peut l’arrêter ([Ce qui est construit, et jusqu’où c’est essayé](status.md#extensions)). [Les extensions](settings.md#extensions)
    - **Les vacances scolaires** : **S’abonner à un agenda…** ▸ un agenda officiel de vacances, votre zone ; un événement de chaque semaine peut alors s’y mettre en pause. Avec Skolengo 0.2.0, les vacances de l’établissement viennent déjà : gardez l’un des deux, sinon elles se montrent deux fois. [Vacances et jours fériés](hours.md#vacations-and-holidays)
5. **Les jours de garde.** Dans l’agenda de l’enfant, des événements d’une journée entière titrés du nom du parent (« Avec Sam »), qui se répètent **Toutes les** 2 semaines si c’est le rythme. Sioul les lit pour une seule chose : proposer qui se charge d’un événement qui tombe ce jour-là. [Les événements des enfants](agenda.md#childrens-events)

## Un adulte pour chaque événement {#one-adult-for-each-event}

Rien à régler. Un événement qui arrive dans l’agenda d’un enfant sans personne pour s’en charger est demandé une fois, sous la ligne de tête de l’Agenda : « Tom : « Dentiste », mardi 10 novembre à 10:00. Qui s’en charge ? », avec, proposé en premier, qui se charge d’habitude de ce type, sinon qui a l’enfant ce jour-là.

- **Moi** met une doublure dans votre propre agenda, qui suit l’événement de l’enfant, avec votre temps autour, votre rappel et vos trajets ; dans un agenda de travail, un événement de santé ou d’école dit seulement « Absence ».
- **Demander à Sam de s’en charger** : avec Sioul, celui de l’autre parent le lui demande ; sans lui, une invitation attend dans vos brouillons que vous l’envoyiez.
- **Qui fait quoi**, à côté de l’agenda de l’enfant dans **Agendas**, montre la semaine avec qui se charge de chaque événement et de chaque tâche, jamais un compte de qui en a fait le plus.
- **Après le dentiste ou un bilan** dont vous vous êtes chargé·e, une tâche « Prendre le prochain rendez-vous de dentiste de Tom » arrive dans la liste de l’enfant ; un interrupteur les arrête.

Jusqu’ici, la doublure et les invitations n’ont été essayées que sur des imitations des serveurs, pas sur Google, Outlook ou Nextcloud. [Les événements des enfants](agenda.md#childrens-events)

## Ce qu’il faut emporter {#what-to-bring}

- **À un rendez-vous.** Sur l’événement de l’enfant, **Ajouter des étapes et une liste** sur sa carte : « À emporter : carnet de santé, carte Vitale ». Votre rappel pour partir nomme ce qui n’est pas encore coché, trois choses au plus ; cochez-les au guichet. Une liste écrite dans les notes de l’événement lui-même (**Ajouter une liste à cocher**, dans son formulaire) se coche aussi, sans que le rappel la nomme. [Une liste à cocher](tasks.md#a-list-to-tick), [Un rendez-vous et ce qui y mène](going-further.md#an-appointment-and-its-steps)
- **Le sac entre deux maisons.** Une tâche, « Le sac de Tom pour chez Sam », avec sa liste à cocher (affaires de sport, flûte, une copie de la carte Vitale), liée au jour de garde par **Son rendez-vous…**, pour que sa date suive ce jour-là. **Pas besoin cette fois** sur un élément n’est ni fait ni manqué. **Revient**, sur une tâche, propose chaque jour, semaine, mois ou année, pas une semaine sur deux : refaites la tâche du sac pour chaque séjour. [Une tâche avant un événement](tasks.md#a-task-before-an-event)
- **Les trajets.** Sur la carte du rendez-vous, **Ajouter un trajet…** ; quand un parent dépose l’enfant et l’autre le reprend, **Qui ramène Tom**. [Y aller, et en revenir](going-further.md#getting-there-and-back)

## Les papiers d’un enfant {#a-childs-papers}

Dans **Papiers**, le champ **Pour** d’un papier nomme l’enfant : carte d’identité, carte Vitale, carnet de santé, chacun avec où il en est, aussi sur la page de l’enfant. À 16 et à 18 ans, une ligne sur la page de l’enfant dit ce qui lui revient, et **Ce que Sioul garde sur Tom…** fait un PDF de ses papiers, agendas et lettres, à lui remettre. [Les papiers](papers.md#papers), [Vos proches](contacts.md#household)

## Une journée avec Sioul {#a-day-with-sioul}

Noa, Léa (12 ans) et Sam, l’autre parent de Léa, dans la ville inventée d’Exempleville. Un jeudi, la veille du départ de Léa chez Sam.

- **7 h 30.** **Ce qui vient** : les cours de Léa venus du lien de l’école, relus dans la nuit, le cours de 15:00 du jour désormais à 16:00 ; la journée de Noa dessous. Rien n’a sonné pour l’emploi du temps : les cours de Léa sont le temps de Léa, pas celui de Noa.
- **9 h**, les heures de démarches de Noa. Sous la ligne de tête de l’Agenda, une fois : « Léa : « Orthodontiste », mardi 10:00. Qui s’en charge ? », Sam proposé en premier, puisque mardi est un jour « Avec Sam ». **Demander à Sam de s’en charger**.
- **9 h 10.** Le courriel de l’école sur une sortie devient une tâche, « Signer l’autorisation de sortie de Léa », demandée pour vendredi ; le plan la place aux heures de démarches.
- **13 h 20.** Le dentiste, dont Noa se charge. Le rappel a dit quand partir, quel bus, et « À emporter : carnet de santé, carte Vitale » ; les deux sont cochés au guichet. De retour, « Prendre le prochain rendez-vous de dentiste de Léa » attend dans la liste de Léa.
- **17 h 30.** « Le sac de Léa pour chez Sam », avant le « Avec Sam » de demain, est l’étape de **Maintenant**, sa liste ouverte ; la flûte est **Pas besoin cette fois**.
- **Le soir.** Rien de l’école ni de l’autre maison n’atteint Noa. **Qui fait quoi** est là si Noa regarde, sans score.

## Ce que Sioul ne fera pas pour vous {#what-sioul-will-not-do}

- Compter ou comparer ce que chaque parent a fait : il garde des actes (« Sam s’en est chargé le 3 novembre »), jamais un score.
- Surveiller un enfant : aucune position, aucune lecture des messages d’un enfant.
- Écrire à l’école ou à l’autre parent de lui-même : une invitation attend dans vos brouillons.
- Donner à qui que ce soit, un agent d’IA compris, ce qu’un autre parent partage de son temps : cela dit seulement « Sam est occupé à ce moment-là » quand vous choisissez qui se charge d’un événement.
- Décider de la garde, ou tenir un registre fait pour servir de preuve.

## Pas encore là {#not-there-yet}

- **Les devoirs** : Sioul n’apporte aucun travail à faire, ni de PRONOTE ni de Skolengo.
- **Un agenda de garde à lui**, avec des jours échangés, demandés et répondus.
- **Une tâche qui revient une semaine sur deux**.
- **Des enfants avec chacun son compte Skolengo** : l’extension lit les élèves d’une seule connexion.
- **Essayé pour de vrai** : un lien PRONOTE, l’année entière et les vacances de Skolengo (0.2.0), et la doublure et les invitations sur Google, Outlook ou Nextcloud.

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

La recherche sur les parents, les enfants et les deux maisons est dans les notes des développeurs : [Agendas (en anglais)](https://sioul.aurelienpierre.com/dev/research/agendas.html) et [Persons (en anglais)](https://sioul.aurelienpierre.com/dev/research/persons.html), et dans le [Pourquoi cela fonctionne ainsi](contacts.md#why-it-works-this-way) de la page Contacts.
