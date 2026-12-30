
# Comment Sioul est construit {#how-sioul-is-built}

Un outil fait pour décharger une personne de ses démarches ne peut pas lui confier un serveur à faire tourner. Sioul n’en a donc aucun : vos appareils font le travail entre eux, par les comptes et l’espace de stockage que vous avez déjà. Cette page dit comment, ce que cela rend possible, et où cela s’arrête aujourd’hui. Le détail de chaque partie est sur sa propre page : [Partager entre vos appareils](sharing.md), [Vie privée et sécurité](privacy-security.md), [Votre administratif reste utilisable sans Sioul](without-sioul.md).

## Aucun serveur, par principe {#no-server}

- **Aucune base de données centrale.** Rien ne rassemble les données de qui que ce soit en un seul endroit : chacun de vos appareils en garde sa propre copie complète, dans des fichiers ordinaires et des formats standard, ceux de Sioul scellés sur le disque d’un ordinateur. Vos courriels, vos agendas, vos tâches et vos contacts restent sur les serveurs de vos propres comptes (IMAP, CalDAV, CardDAV), où n’importe quel autre logiciel les lit aussi. Rien ne parvient au développeur.
- **Aucun serveur de Sioul à faire tourner.** Rien à installer sur une machine à vous, à louer, à mettre à jour ou à protéger.
- **Aucune tâche de fond à mettre en place.** Pas de scripts à écrire, pas de tâches planifiées, pas de Cron. Ce qui doit continuer de tourner tourne sur un appareil que vous avez déjà sur vous (ci-dessous).

## Le téléphone fait le travail qui ne s’arrête jamais {#the-phone-does-the-work-that-never-stops}

Un ordinateur se met en veille, se ferme et voyage dans un sac. Un téléphone Android reste allumé toute la journée, sur le réseau, près de vous, et Sioul le lie étroitement à vos ordinateurs. Ce qui doit continuer pendant que tous les ordinateurs sont fermés tourne donc sur le téléphone, en arrière-plan, avec une seule notification discrète (« Sioul tient vos appareils à jour ») :

- **vos appareils tenus à jour** : « Ne pas déranger » activé sur un ordinateur arrive sur le téléphone en quelques minutes, et un médicament noté pris sur un appareil est connu des autres ([Partager, sur Android](sharing.md#on-a-phone)) ;
- **les appels filtrés** selon les règles que vous fixez, depuis n’importe quel appareil ([Les appels](calls.md)) ;
- **vos courriels relevés et triés** : chaque nouveau courriel vérifié, votre propre filtre à indésirables déplaçant ce qu’il doit dans le dossier des indésirables, vos filtres des courriels agissant sur le serveur ([ci-dessous](#mail-sorted-for-every-client)).

Le téléphone se réveille toutes les deux à quinze minutes, et dort entre deux. Mesuré sur un téléphone en octobre 2026, en données mobiles, cela a coûté environ 4 % de la batterie en près de quinze heures.

**Ce qu’il lui faut** : le partage mis en place sur le téléphone (le travail en arrière-plan commence avec lui) ; **Garder ce téléphone à jour en arrière-plan**, activé tant que vous ne le désactivez pas, dans **Paramètres ▸ Appareils**, la carte de ce téléphone ; **Autoriser en arrière-plan** au même endroit, sinon Android peut arrêter Sioul pour ménager la batterie ; et le mot de passe de chaque compte de courriel saisi une fois sur le téléphone, puisque les mots de passe ne voyagent jamais.

**Quand le téléphone relève les courriels** : tous les quarts d’heure toute la journée, et toutes les heures pendant la nuit déclarée dans vos [heures](hours.md) (une sieste aussi), quoi qu’il vous parvienne, pour que vos courriels soient triés sur le serveur jour et nuit. Il ne dit rien tant que rien ne vous joint : ce qu’il relève n’est dit que comme le disent vos heures et [ce qui vous joint](notifications.md). La nuit, comme d’habitude, rien n’est dit ; au matin, « Le Porche ouvre » nomme ce qui est arrivé. Quand quelqu’un de **Passent toujours** peut vous joindre la nuit, le téléphone regarde alors aussi tous les quarts d’heure. Ces passages viennent avec les réveils habituels du téléphone : sa radio ne se réveille pas plus souvent ; chacun coûte une connexion par adresse.

## Configurer une fois, chaque appareil suit {#configure-once}

- **Une seule configuration pour tous vos appareils.** Vos comptes, vos filtres des courriels, vos règles, vos heures, qui peut vous joindre et le reste de vos paramètres se règlent sur un appareil et parviennent aux autres, scellés, paramètre par paramètre, le changement le plus récent l’emportant. Les comptes voyagent sans leur mot de passe : chaque appareil demande le sien une fois, saisi ou [tiré de Bitwarden](accounts.md#an-account-from-your-other-device).
- **Ce qui appartient à un appareil se dit de lui, depuis n’importe quel appareil.** Son nom ; ce à quoi il sert (**Travail**, **Vos démarches**, **Loisirs** : un téléphone gardé pour le travail, un autre pour la vie personnelle) et ce qui y vient à chaque moment ; le numéro d’un téléphone et qui peut y sonner. Vous le dites une fois, depuis l’appareil que vous avez en main, et cela voyage avec le reste ([À quoi sert chaque appareil](hours.md#what-each-device-is-for), [Plusieurs téléphones](calls.md#several-phones)).
- **Ce qui reste sur un seul appareil** : l’endroit où sont ses dossiers, son fuseau horaire, la lecture du texte sur son écran, ce qu’il est, s’il se tient à jour en arrière-plan, si son filtre à indésirables y apprend, et les parties qu’il partage ([Ce qui voyage avec vous](settings.md#what-travels-with-you)).

## Un espace de stockage que vous avez déjà, comme point de rencontre {#a-shared-drive}

- **N’importe quel stockage avec une application de synchronisation.** Vos appareils se retrouvent dans un dossier que transporte une application de synchronisation que vous utilisez déjà : Nextcloud, Dropbox, Syncthing, Google Drive, OneDrive, ou une autre. Avec un serveur Nextcloud (celui de Murena et ownCloud compris), Sioul peut aussi lire et écrire ce dossier lui-même par WebDAV, et un téléphone n’a alors besoin d’aucune autre application ([Fonctionne avec](compatibility.md#sharing-between-your-devices)).
- **Aucune course entre appareils.** Chaque appareil n’écrit que son propre fichier dans le dossier, et ne touche jamais à ceux des autres : deux appareils n’écrivent jamais le même fichier, si bien que l’application de synchronisation n’a jamais à choisir entre eux. Chaque changement est fusionné entrée par entrée, le plus récent l’emportant, selon une horloge qui ne revient jamais en arrière ; une note changée sur deux appareils garde ses deux versions. L’application de synchronisation n’a qu’à transporter les nouveaux fichiers et ceux qui grandissent, en retard ou dans le désordre ([Comment cela marche](sharing.md#how-it-works)).
- **Seulement des données scellées.** Chaque changement est chiffré sur votre appareil avant d’être écrit dans le dossier, avec une clé tirée d’une phrase de passe que vous choisissez : le stockage et qui le fait tourner voient quel appareil a écrit, quand et combien, jamais quoi ([Ce que cela protège](sharing.md#what-it-protects-and-what-it-cannot-hide)). Une exception est à votre choix : vos notes, vos papiers et vos courriers peuvent aller sur votre Nextcloud en fichiers ordinaires, pour que Nextcloud Notes et Obsidian les y lisent ([Fichiers ordinaires sur votre serveur](sharing.md#plain-files-on-your-server)).

## Ce que cela rend possible : des courriels triés pour tous les logiciels {#mail-sorted-for-every-client}

Vos filtres des courriels et votre propre filtre à indésirables agissent sur le serveur IMAP lui-même : un courriel y est déplacé, archivé, marqué comme lu, suivi, doté d’un mot-clé ou mis dans le dossier des indésirables, pas seulement dans la fenêtre de Sioul. Tout logiciel de messagerie trouve donc la boîte de réception déjà triée : Sioul sur vos autres appareils, et tout autant un webmail, Thunderbird ou l’application de messagerie de votre téléphone.

- **Réglés une fois, appliqués par un seul appareil, le téléphone d’abord.** Vos filtres voyagent avec vos paramètres. L’ordinateur dont vous vous servez trie vos courriels tout de suite, dès leur arrivée. Le reste du temps, tant qu’un téléphone reste à jour en arrière-plan, c’est lui qui les trie, et vos ordinateurs lui laissent le tri ; sans téléphone qui tourne, l’ordinateur dont vous vous êtes servi en dernier s’en charge. Chaque courriel est marqué sur le serveur avant d’être déplacé : il est trié une fois, même pendant qu’un appareil passe le tri à un autre. Si le téléphone s’arrête (éteint, sans batterie), un ordinateur reprend le tri dans l’heure et demie, et trie ce qui est arrivé entre-temps ([Filtres](mail.md#filters)).
- **Tenus par le téléphone.** Avec le téléphone en arrière-plan, cela continue pendant que tous les ordinateurs sont fermés, au rythme dit plus haut.

Un tri que tous les logiciels voient demande d’habitude un serveur à soi, qui fait tourner des scripts à heures fixes. Ici, il demande le téléphone que vous avez de toute façon sur vous, et les comptes que vous avez déjà.

## D’où cela vient : Virtual Secretary {#virtual-secretary}

L’auteur de Sioul a écrit [Virtual Secretary](https://github.com/aurelienpierreeng/VirtualSecretary), commencé en octobre 2022 : un cadriciel Python pour se connecter aux serveurs de courriels, de contacts et d’agendas, et écrire des règles automatiques pour un travail efficace (en anglais : « a Python framework to connect to email/contacts/agendas servers and write automated rules for efficient workflows »). C’était le prototype de la façon de travailler de Sioul : des filtres qui recoupent courriels, contacts et agendas, et trient les courriels sur le serveur IMAP. Chaque filtre était un script Python, et les faire tourner en arrière-plan demandait un serveur et une tâche Cron toutes les dix minutes. Cela convient à qui fait tourner un serveur ; c’est hors de portée de la plupart des personnes pour qui Sioul est fait.

Sioul prolonge cette façon de travailler sans scripts Python, sans Cron et sans serveur : les filtres sont des phrases dans un éditeur calme, et c’est le téléphone qui veille.

Les outils de langue de Sioul viennent aussi de là. Son découpage du texte, par lequel lisent le filtre à indésirables comme les sujets des courriels, est celui de Virtual Secretary, réécrit en Rust : la même normalisation, les mêmes marques à la place des liens, des dates, des prix et autres, la même racinisation pour le français et l’anglais. La façon dont Virtual Secretary classait les courriels (des vecteurs de mots appris avec fastText, moyennés sur un courriel et confiés à une machine à vecteurs de support, dont la méthode de Platt change les scores en probabilités) survit comme l’un des deux modèles du filtre à indésirables. Celui par défaut est désormais le classifieur de fastText lui-même, qui s’est mesuré meilleur sur de vrais courriels ; tous deux sont repliés en une table compacte que lit chaque appareil, téléphones compris ([Votre filtre à indésirables](mail.md#your-own-spam-filter) ; pour qui développe, [ce que le filtre à indésirables a pris à Virtual Secretary, en anglais](https://sioul.aurelienpierre.com/dev/virtual-secretary.html#what-the-spam-filter-took-from-virtual-secretary)).

## Pas encore là {#not-there-yet}

- **Un téléphone qui ne partage pas** : le travail en arrière-plan ne tourne qu’une fois le partage mis en place sur le téléphone.
- **D’autres téléphones que ceux d’Android** : aucun.
