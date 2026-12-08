
# Sioul pour les développeurs {#for-developers}

« Mon travail arrive en tickets et en pull requests, ses nouvelles en courriels, et ce que j’apprends ne finit nulle part. »

Sioul apporte en tâches les tickets et les pull requests qui sont à vous, dans le même plan que le reste de votre travail, y lie les courriels de GitHub, et garde vos notes à côté. Il lit GitHub et n’y écrit jamais. Cette page relie les places qui le font en une mise en place et une journée ; chaque étape finit par la page qui dit le reste.

## La mise en place, une fois {#set-it-up}

1. **L’extension GitHub, avec un jeton qui lit.** Dans **Réglages ▸ Extensions**, la ligne de GitHub : **Activer**, puis **Se connecter…**. **En créer un sur github.com** ouvre la page de GitHub avec ses droits remplis (tickets, pull requests et métadonnées, en lecture seule, pour un an) ; choisissez les dépôts, tous les vôtres ou certains, créez le jeton, et collez-le dans le formulaire de Sioul. Il reste dans le trousseau de votre système. Quand il prend fin, GitHub le refuse, Sioul le dit, et un nouveau va au même endroit. Si vous utilisiez le connecteur GitHub propre à Sioul (Sioul 0.1.0), **Activer** déplace votre liste et votre jeton, en reliant les mêmes tâches au lieu de les copier. [Extensions](settings.md#extensions)
2. **Ce qui arrive.** Quatre ensembles, chacun apporté seulement quand vous lui donnez une liste de tâches sur la ligne de l’extension : **Qui vous sont attribués**, **Relectures qui vous sont demandées**, **Ouverts par vous**, **Qui vous mentionnent** ; un ensemble sans liste reste **Pas apporté**. Ils sont mis à jour avec les autres extensions, et peu après l’arrivée des courriels de notification de GitHub. Une liste compte comme du travail si vous la réglez ainsi : ses tâches viennent alors à vos heures de travail.
3. **Un projet par dépôt**, ou par client : sur la page du projet, **Les courriels qui arrivent ici tout seuls** ▸ **Ajouter une règle**, avec le nom du dépôt dans **Mots dans le sujet** (`fernhill-site`). Les nouvelles tâches du dépôt vont dans ce projet, et les courriels de GitHub sur lui aussi. [Les courriels qui arrivent ici tout seuls](projects.md#mail-that-comes-here-by-itself)
4. **Regarder, ou planifier.** Dans Agenda ⚙ ▸ **Vos agendas**, les **Détails…** de la liste GitHub ont **Ses tâches dans votre plan** : activé, ses tâches prennent du temps dans votre plan comme les autres ; décoché, elles restent sur la page Tâches pour être regardées, et ne prennent aucun temps dans **Maintenant**, la Journée ou la Semaine. [Plusieurs agendas](agenda.md#several-agendas)

## Ce qui est à GitHub, et ce qui reste à vous {#what-github-owns}

- **À GitHub** : le titre et le lien, réécrits quand ils changent ; s’il est ouvert. Fermé là-bas, il est fait ici (abandonné quand il est fermé comme non prévu ou comme doublon) ; rouvert là-bas, il revient.
- **À vous** : une date, une durée, des étapes, un type, un projet, des notes, une liste à cocher. Ils restent malgré les changements de GitHub. Une tâche que vous avez marquée faite ou abandonnée ici le reste tant qu’elle reste ouverte là-bas.
- **Plus à vous** (plus attribué, la relecture donnée) : il est abandonné ici une fois, jamais supprimé, et ne disparaît jamais sans trace.
- **Ses courriels** : les courriels de notification de GitHub sur un ticket qui est à vous sont liés à sa tâche, et au projet de cette tâche, à leur arrivée. Un courriel sur un ticket qui n’est pas à vous ne crée rien. L’adresse de réponse que GitHub met dans une notification, qui publierait en votre nom, n’est jamais montrée.

## Des notes qui documentent le travail {#notes}

- **Depuis une tâche** : **Ajouter ▾ ▸ Une note**, sur sa carte, crée une note liée à la tâche et à son projet. [Une tâche, ouverte](tasks.md#a-task-open)
- **Du Markdown simple**, dans votre dossier de notes : un coffre Obsidian ou le dossier de Nextcloud Notes tel quel, `[[liens]]` et `#étiquettes` compris. Une note montre ce qui lui est lié, et ses tâches s’ouvrent depuis elle. [Les notes](notes.md)
- **Une liste à cocher dans une note** (« Version 2.3 » : `- [ ] Changelog`, `- [ ] Tag`) se coche pendant que vous la lisez ; une ligne non cochée est à un clic d’une tâche, **En faire une tâche**, liée à sa note. [Lire et écrire](notes.md#reading-and-writing)

## Une journée avec Sioul {#a-day-with-sioul}

Sacha, qui maintient une bibliothèque libre inventée et travaille pour un client, dans la ville inventée d’Exempleville.

- **9 h.** **Maintenant** : « Relecture : corriger l’analyse des dates (#88) », demandée par une personne qui maintient le projet avec Sacha, dans le projet de la bibliothèque ; pourquoi elle vient maintenant, à peu près 30 minutes. **Commencer**.
- **9 h 40.** Fusionnée sur GitHub. Au tour suivant, trente minutes plus tard au plus, la tâche est faite ici ; ses courriels lui restent liés.
- **10 h.** « Version 2.3 » est une tâche plus grande, avec des étapes ; sa note « Liste de la version 2.3 » s’ouvre depuis sa carte, et ses cases se cochent au fil du travail.
- **14 h.** Un ticket fermé sur GitHub comme non prévu : abandonné ici, sans rien à répondre.
- **17 h.** **Travail fini pour aujourd’hui** : la liste GitHub attend les heures de travail de demain.

## Ce que Sioul ne fera pas pour vous {#what-sioul-will-not-do}

- Écrire quoi que ce soit sur GitHub : ni commentaire, ni étiquette, ni fermeture, ni fusion.
- Lire votre code ou votre intégration continue.
- Atteindre GitLab, Codeberg ou un serveur GitHub Enterprise.

## Pas encore là {#not-there-yet}

- **Essayé pour de vrai** : la liste GitHub de Sioul n’a été essayée que sur une imitation de l’interface de GitHub, jamais sur GitHub lui-même ni avec de vrais courriels de notification.
- **Les notifications de GitHub en tant que telles** : elles arrivent par courriel ; Sioul n’en lit aucune dans la liste que tient GitHub.
- **Les personnes de vos fils de discussion** en contacts.
