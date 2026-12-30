
# Comment Sioul est testé {#testing}

Sioul garde vos courriels, vos rendez-vous, votre argent et vos médicaments. Cette page dit comment son code est vérifié avant de vous parvenir, et où s’arrêtent ces vérifications. Ce avec quoi chaque partie a été essayée pour de vrai, partie par partie : [Ce qui est construit, et jusqu’où c’est essayé](status.md).

## Chez GitHub, sur quatre systèmes {#ci}

Le code de Sioul est testé par GitHub sur ses propres machines (`.github/workflows/`) :

- **Pour chaque lot de modifications, sous Linux** (« Fast tests ») : les tests que les modifications peuvent toucher, dans des dossiers faits vides pour l’occasion, et les pages de la fenêtre ; avant eux, les contrôles qui ne lisent que les fichiers : chaque phrase existe dans chaque langue et se lit, le coffre scellé n’est atteint que par sa porte, aucune page n’affiche de long texte. Le lot est intégré une fois qu’ils passent. Tous les tests tournent chaque nuit.
- **Chaque nuit, sous Windows et macOS** (« Night tests ») : tous les tests sauf ceux de la fenêtre, quand quelque chose a changé. Ce qui échoue là est réparé le lendemain.
- **Avant chaque version, sous Linux, Windows et macOS** (« Build on three systems ») : la fenêtre et la ligne de commande sont construites comme elles sont publiées, et tous les tests tournent, les plus longues simulations du partage comprises. Sans cela, la version est refusée.
- **Android** (« Android ») : le paquet du téléphone (un APK) est construit et signé, vérifié pour les pages mémoire de 16 Ko d’Android, et vérifié sans aucune construction de test dedans.
- **La couverture** : une exécution à part, une fois par semaine, mesure quelles lignes les tests atteignent, et SonarQube Cloud lit le code à la recherche de bogues et de points faibles.

La documentation des développeurs est construite avec le site, ses avertissements comptés comme des erreurs.

## Tests unitaires et d’intégration {#tests}

Sioul a plus de six mille tests, écrits à côté du code qu’ils vérifient, en Rust. La plupart vérifient une règle : le doute sur un médicament, le total d’une facture, la façon dont le domaine d’un projet se lit. D’autres suivent un chemin entier : un courriel récupéré, rangé sur le Porche et auquel on répond ; une tâche créée sur un appareil et retrouvée sur un autre ; un dossier de partage ouvert par un second appareil.

- **Deux fois, côte à côte**, avant qu’un changement n’entre : les tests d’une partie tournent ensemble, autant que la machine a de fils, puis à nouveau sur les dossiers que la première fois a écrits. Un test qui laisse quelque chose derrière lui, ou qui dépend d’un autre, échoue la seconde fois.
- **Dans des dossiers faits pour eux** : un test qui écrit les fichiers de Sioul refuse de tourner dans des dossiers qui ne portent pas la marque des dossiers faits pour les tests. Vos propres fichiers ne sont jamais touchés par des tests lancés sur votre ordinateur.
- **Dans les deux langues** : les tests de la fenêtre tournent en français et sans langue réglée, et comparent les mots de la langue en cours, jamais un texte anglais.
- **Les pages de la fenêtre** : 203 fichiers de tests QML font tourner chaque page et chaque boîte de dialogue sur une doublure de Sioul qui note chaque appel : un glissement dans la vue du jour, un médicament marqué, le Retour d’une boîte de dialogue, rien au-delà du bord d’un téléphone. Un test peut tourner sur le jeu de pages du téléphone à la place.
- **Avant une version** : un script fait tout tourner d’un coup, sur des dossiers neufs (`tools/final-pass.sh`), et la fenêtre de démonstration est ouverte à la taille d’un téléphone, en français, ses images regardées.

## Des doublures, jamais vos comptes {#stand-ins}

Les tests automatiques de Sioul, ceux d’intégration compris, tournent contre des programmes qui imitent un service, jamais contre les comptes personnels de quiconque, ni de vraies boîtes aux lettres ni de vrais agendas. L’usage réel et les essais à la main sont consignés à part, sur la [page d’état](status.md) :

- **Le courriel** : GreenMail, un serveur IMAP et SMTP fait pour les tests, qui accepte tout identifiant, lancé à la main sur un ordinateur pour les tests qui demandent un vrai serveur de courriel.
- **Les contacts et les agendas** : dans les tests, une doublure CalDAV et CardDAV de Sioul (jetons de synchronisation, connexions coupées, réponses lentes, refus) ; à la main, Radicale, un serveur CalDAV et CardDAV, démarré sans mot de passe.
- **Les tâches de Google, la connexion de Microsoft, des pages web** : de petits serveurs doublures de Sioul, dans les tests, qui répondent comme le vrai service, refus et erreurs compris.
- **Un profil de démonstration** : des courriels, des personnes, des rendez-vous et de l’argent inventés, faits par un script (`make-demo.py`), pour les images de la fenêtre et pour mesurer sa vitesse.

Ce qui est essayé avec un vrai service ou un vrai appareil, et lequel, est dit partie par partie sur la [page d’état](status.md).

## Le téléphone, par adb {#android}

GitHub construit, signe et vérifie le paquet du téléphone (plus haut) ; ce que fait le téléphone est essayé sur de vrais appareils, puisque le comportement propre d’Android (les alarmes, son service en arrière-plan, les notifications, le fournisseur des SMS) s’imite mal. Un paquet d’essai, sous un identifiant d’application à lui, est installé à côté du Sioul en usage, si bien que rien d’un essai n’atteint ses données :

- **Installé et piloté par USB** avec l’outil d’Android, adb : chaque écran regardé depuis une capture fraîche, rien de touché à l’aveugle.
- **Son journal lu** avec logcat, où Sioul écrit sous l’étiquette `sioul` ; avec **Paramètres ▸ Appareils ▸ Diagnostic** activé, un ordinateur peut lire les fichiers de Sioul sur le téléphone pour un diagnostic, jusqu’à ce qu’on le désactive.
- **Le Java du téléphone sur un ordinateur** : ses classes sont compilées et vérifiées contre les interfaces d’Android sur un ordinateur aussi (les vérifications JVM), chaque lecteur des fichiers du téléphone contre une doublure.

## Ce que fait une coupure de courant ou un disque plein {#power-and-disk}

Sur un ordinateur, Sioul scelle ce qu’il garde sur le disque ([Vie privée et sécurité](privacy-security.md#what-stays-on-your-computer)). Son coffre est testé contre les pannes que rencontre un disque :

- **Une coupure de courant à chaque étape d’une écriture** (`a_power_cut_at_every_step_leaves_the_old_content_or_the_new`) : l’écriture est arrêtée avant la mise sur disque, avant et après le renommage, avant et après sa ligne de journal ; à chaque fois, le fichier se relit entier, tel qu’il était ou tel qu’il a été écrit, jamais à moitié.
- **Une coupure de courant pendant qu’une liste est repliée** (`a_power_cut_while_a_list_is_folded_loses_nothing`).
- **Un disque plein** (`the_disk_full_keeps_the_old_file_and_versions_go_first`, `the_disk_full_in_the_middle_of_a_write`) : l’ancien fichier reste, et les versions antérieures sont les premières à faire de la place.
- **Un fichier d’état qui ne se lit plus** est mis de côté une fois et repart de zéro ; un fichier à vous qui ne se lit plus n’est jamais écrasé ([Votre administratif reste utilisable sans Sioul](without-sioul.md#what-is-sioul-s-own)).

## Des échanges entre appareils interrompus {#interrupted}

Vos appareils partagent par un dossier qu’une application de synchronisation porte, et qui peut amener les fichiers en retard, en morceaux, ou deux fois ([Le partage entre vos appareils](sharing.md)). Le partage est testé contre cela :

- **Une série amenée avant la fin de la précédente** (`a_round_brought_before_the_end_of_the_one_before_loses_nothing`), et une série complète lue en partie, qui ne fait jamais tenir pour connu ce qui la précède.
- **Un échange arrêté à mi-chemin** : ce qu’il a écrit dans vos fichiers est d’abord noté dans un journal, si bien que l’échange suivant ne le prend jamais pour une modification à vous et ne le renvoie jamais avec une horloge plus tardive ; un changement de réglage arrêté à mi-chemin ne double rien (`a_switch_stopped_half_way_doubles_nothing`).
- **Une récupération depuis le serveur interrompue** : le dossier de partage lu par WebDAV, jamais pris pour une récupération entière (`a_first_look_cut_short_is_never_taken_for_a_whole_one`, `a_listing_cut_short_is_no_listing`) ; la première récupération d’un agenda, reprise à la synchronisation suivante (`an_interrupted_pull_resumes`).
- **Les restes d’un plantage** : une mémoire écrite à l’avance, des brouillons à moitié enregistrés, sont balayés une fois vieux d’une heure, jamais tout de suite.

## Accessibilité {#accessibility}

Ce qui existe, et ce qui le teste, à part de ce qui n’a pas été essayé :

- **Ce qui existe** : des chemins au clavier (Tab, les flèches, Entrée et Espace, et la touche Menu dans le tableau des règles) à travers les onglets des vues, le tableau des règles et la fiche d’une règle, entre autres pages ; dans le tableau des règles et la fiche d’une règle, aucune touche de lettre ne fait rien, quelle que soit la disposition du clavier ; sur un téléphone, les pages prennent une disposition à elles (le menu dans un tiroir, le tableau des règles en deux lignes par règle) ; de nombreux contrôles portent des noms pour les lecteurs d’écran, par l’accessibilité de Qt.
- **Ce que vérifient les tests automatiques** : les tests QML mènent des pages au clavier seul (le tableau des règles parcouru et une règle faite au clavier, les onglets des vues), disposent les pages à la largeur d’un téléphone sans rien au-delà de son bord, et lisent les noms que certains contrôles donnent aux lecteurs d’écran.
- **Un premier passage automatique, du point de vue d’un lecteur d’écran** (décembre 2026) : la fenêtre a tourné sur un profil de démonstration, sur un affichage à elle, et a été lue par le bus d’accessibilité du bureau (AT-SPI) comme un lecteur d’écran la lit : le rôle, le nom, les états et les relations de chaque contrôle sur le Porche, les Courriels (la liste, un courriel, une réponse en cours d’écriture), les Tâches, l’Agenda, les Contacts, les Notes, chaque onglet des Paramètres, la page des Règles et la fiche d’un rendez-vous ; l’ordre de Tab sur chacun ; Échap sur une fiche ; la fenêtre à 200 %. C’est un programme qui lit ce qu’un lecteur d’écran entendrait, **pas un essai par des personnes handicapées, et aucun lecteur d’écran n’a parlé**. Il a trouvé qu’aucune ligne d’une liste ne pouvait prendre le focus du clavier, si bien qu’un courriel, un événement, un contact ou une note ne s’ouvraient pas sans souris ; que le focus sortait de la vue sur les longues pages et se perdait quand une fiche se fermait ; que les champs de recherche, les parties d’un courriel en cours d’écriture, le texte d’un courriel lu et certains réglages n’avaient pas de nom ; que certains choix n’étaient nommés que par leur valeur ; que « non lu » et les marques d’une ligne de courriel n’étaient montrés que par un point et des icônes ; que la ligne d’un contact et une fiche n’avaient pas de nom. Chacun a été corrigé, et les tests QML des pages principales échouent désormais sur tout contrôle qu’elles montrent sans nom en mots. Ce qui reste ouvert : les dix-huit arrêts de la colonne des lieux avant une page, les contrôles de la barre de titre en dernier dans l’ordre de Tab, une section du Porche qui ne dit pliée ou dépliée que dans sa description, la couleur de l’adresse sur une ligne de courriel quand plusieurs adresses se mêlent, `Ctrl+1` à `Ctrl+0` sur une disposition dont les chiffres demandent Maj (BÉPO, AZERTY), que ce passage n’a pas pu essayer. À 200 %, rien n’était coupé ni ne se chevauchait ; les mots longs sont abrégés là où une ligne manque de place, leurs mots entiers gardés pour les lecteurs d’écran.
- **Une revérification de ce passage sur le programme installé** (11 décembre 2026, de la même façon : un profil de démonstration, un affichage à part, la fenêtre lue par AT-SPI, sans qu’aucun lecteur d’écran ne parle) : Tab atteignait les lignes du Porche, des Courriels, des Tâches, de l’Agenda, des Contacts et des Notes ; Espace ouvrait une ligne sur le Porche, les Tâches, l’Agenda, les Contacts et les Notes ; une liste défilait jusqu’à la ligne atteinte par Tab ; Échap rendait le focus à la ligne qui avait ouvert une fiche ou un volet ; les champs, l’expéditeur d’un courriel, les marques d’une ligne de courriel, les lignes des contacts et les fiches étaient dits en mots. Elle a trouvé trois manques : Espace n’ouvrait pas un courriel dans les Courriels (seule Entrée le faisait) ; Haut et Bas faisaient défiler le Porche au lieu d’aller d’une ligne à l’autre ; dans la liste de l’Agenda, Haut ne faisait rien et Bas perdait le focus. Ils ont été corrigés (décembre 2026) : les flèches vont de ligne en ligne dans les listes du Porche, des Courriels, des Tâches, de l’Agenda, des Contacts et des Notes, au-delà des boutons propres à une ligne et d’un jour à l’autre de l’Agenda, Début, Fin, Page précédente et Page suivante avec elles, et Espace comme Entrée ouvrent un courriel, sur la ligne d’un ordinateur comme sur celle d’un téléphone ([Touches](first-steps.md#keys)). Les tests QML mènent désormais le Porche, la liste de l’Agenda et les Courriels par ces touches, à la largeur d’un ordinateur et à celle d’un téléphone, et vérifient que la ligne où se pose le focus est nommée en mots. Encore ouvert depuis la revérification : tant qu’un courriel lu est ouvert dans les Courriels, le focus est là où un lecteur d’écran ne peut pas le dire ; après un changement de page par sa touche, le focus reste sur la page quittée ; Tab depuis une ligne continue le long de la liste avant d’atteindre les boutons d’une fiche ouverte.
- **Ce qui n’est pas encore consigné** : aucun essai avec des technologies d’assistance (lecteurs d’écran, contrôle par contacteur ou par la voix, agrandissement de l’écran), ni avec des personnes handicapées. Tant qu’il n’y en a pas, rien n’est affirmé de la façon dont Sioul fonctionne avec elles.

### Aider à essayer l’accessibilité de Sioul {#help-test-accessibility}

Sioul est fait pour les personnes à qui l’administratif coûte le plus, et personne qui dépend d’une technologie d’assistance ne l’a encore essayé. Si vous utilisez un lecteur d’écran (Orca sous Linux, NVDA sous Windows, TalkBack sous Android), l’agrandissement de l’écran ou un grand texte, le contrôle par contacteur ou par la voix, ou une disposition de clavier autre que QWERTY (AZERTY, BÉPO, Dvorak…), votre essai est celui qui manque à cette page.

- **Comment** : [installez Sioul](install.md) sur un appareil dont vous vous servez, essayez ce que vous feriez de toute façon (lire le Porche, votre boîte de réception pour tout ce qui demande votre attention ; ajouter une tâche ; faire une règle), et dites ce qui a marché et ce qui n’a pas marché dans [un ticket sur GitHub](https://github.com/aurelienpierre/sioul/issues/new) : votre système et sa version, la technologie d’assistance et sa version, ce que vous avez essayé, ce que vous attendiez, et ce qui s’est passé. Les tickets sont publics : laissez de côté tout ce qui est personnel, et toute image qui montre le message de quelqu’un.
- **Ce qui suit** : chaque essai est consigné sur cette page et sur [Ce qui est construit](status.md), ce qui marche et ce qui ne marche pas, avec la date et l’installation, et ce qui est corrigé est dit dans les notes de version. Rien n’est affirmé au-delà de ce que montrent les essais.

## Où s’arrêtent les vérifications {#limits}

- Les vrais services changent sans prévenir : un serveur qui répond autrement que sa doublure ne se découvre qu’à l’usage, et c’est dit sur la [page d’état](status.md).
- Les iPhone et les iPad ne sont pas pris en charge, donc pas testés.
- Aucun essai avec des technologies d’assistance ni avec des personnes handicapées n’est encore consigné ; un passage automatique a lu la fenêtre comme un lecteur d’écran l’entendrait ([Accessibilité](#accessibility)).
- macOS est testé par GitHub chaque nuit et avant chaque version, mais personne n’y a encore fait tourner Sioul.
- Les tests sont écrits par les personnes et les agents qui écrivent le code : une relecture indépendante de chaque modification importante cherche ce qui leur a échappé, et ses constats sont corrigés ou listés.
