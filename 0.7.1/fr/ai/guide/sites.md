
# Les sites {#sites}

## En bref {#in-short}

Certains messages ne quittent jamais leur site : la messagerie sécurisée d’une banque, celle de l’hôpital, des impôts, de l’assurance maladie. Les discussions, les appels vidéo et les sites de rencontre vivent aussi dans le navigateur. La page Sites les garde épinglés et connectés, à part de votre navigateur habituel, et retient leurs notifications jusqu’aux heures que vous leur gardez. Votre clé de sécurité marche à l’intérieur, et Bitwarden remplit leurs identifiants quand vous le demandez.

Ces messageries sécurisées existent parce que le courriel ordinaire n’était pas assez confidentiel pour les messages d’une banque ou d’un organisme. Leur réponse a été de vous faire venir à elles, chacune avec son identifiant et son code, pendant que votre boîte reçoit tout au plus un avis : quelque chose vous attend. Sioul les garde ici, en un seul endroit, pour que vous n’ayez plus à les surveiller une à une ; et ses courriels chiffrés sont là pour que ces messages puissent vous revenir par courriel, scellés pour vous seul ([Pourquoi Sioul chiffre les courriels](privacy-security.md#why-sioul-encrypts-mail)).

<figure markdown="span">
  [![La page Sites : son nom, un entonnoir, un bouton de tri et « qui replie la liste ; les sites de ces heures, Chat de l’atelier avec un point pour ses nouvelles et Visios, puis « Autres heures : 3 » ouvert sur Ma banque, Impôts et Caisse santé, en grisé ; Épingler un site, Sites courants et les réglages de la page sous la liste ; à droite, « Un site, à gauche. »](../assets/screens/fr/sites.png){ loading=lazy }](../assets/screens/fr/sites.png "Ouvrir l’image en grand")
  <figcaption>Messageries sécurisées et discussions, connectées une fois.</figcaption>
</figure>

## Protégé par défaut {#what-is-protected}

- Vos sites vivent à part de votre navigateur habituel, dans un navigateur propre à Sioul : ce qu’ils gardent (connexions, cookies, fichiers) reste là.
- Un site ne s’épingle qu’à une adresse `https://` : ce que vous y tapez est chiffré en chemin.
- Le micro, la caméra et le partage de l’écran restent coupés pour les banques, les organismes et les autres messageries sécurisées tant que vous ne les activez pas ; un site qui les demande alors est refusé, et la ligne d’état dit où les activer. L’endroit où vous êtes n’est jamais donné à aucun site.
- L’icône de chaque site est demandée au site lui-même, jamais à un service d’icônes qui apprendrait quels sites vous gardez.
- Votre clé de sécurité vous connecte au site qui la demande, que la boîte de dialogue de Sioul nomme ; ses secrets ne quittent jamais la clé.
- Bitwarden : Sioul lit votre coffre lui-même et n’y écrit jamais. Votre mot de passe principal et vos clés ne sont jamais gardés, et un identifiant n’est rempli que quand vous le demandez.

## Épingler un site {#pinning-a-site}

- **Sites courants ▾** ouvre les sites que l’on garde le plus souvent, environ 400 : pour la France, le Canada (avec le Québec) et les États-Unis (État par État là où cela compte), par groupe : démarches, banques, énergie, téléphone et internet ; et, quel que soit votre pays, discussions, appels vidéo, réseaux sociaux, rencontres. Chaque groupe commence par **Tous**, qui épingle tout le groupe d’un coup ; un site déjà épinglé est coché et laissé tel quel. Ailleurs, épinglez vos organismes et votre banque à la main.
- **Épingler un site** ouvre la carte d’un nouveau site là où vous êtes, le curseur dans sa première ligne : le nom d’un site connu ou un mot de ce nom (« ameli », « proton »), ou n’importe quelle adresse qui commence par `https://`. Entrée l’épingle. Un site connu vient avec son adresse, son type, ses catégories et ce à quoi il sert ; une adresse tapée à la main est nommée d’après son site, et sert à ce à quoi sert son type. Une autre adresse est refusée, de même qu’un site déjà épinglé, chacun dit dans la ligne d’état.

Vous vous connectez une fois, sur le site lui-même. Sioul garde la connexion ; il ne garde jamais lui-même le mot de passe du site.

Sur Android aussi, un site s’ouvre dans Sioul, dans un écran à lui, ou dans votre navigateur là où l’appareil ne peut pas le porter : voir [Sur un téléphone ou une tablette](#on-a-phone-or-a-tablet). Les sites épinglés sur un ordinateur viennent avec les réglages quand vous [partagez entre vos appareils](sharing.md).

## La liste {#the-list}

- **Les sites de ces heures-ci** viennent d’abord. Les autres se replient sous une ligne, « Autres heures : 3 », qui s’ouvre d’un clic. Voir [Les heures](hours.md).
- **Dans votre ordre** : le menu d’un site ▸ **Monter**, **Descendre**. Le bouton de tri les montre plutôt **groupés par type**.
- **L’entonnoir** (« Quels sites ») filtre selon ce à quoi sert un site (travail, vos démarches, loisirs), selon son type, ou selon l’une de vos catégories ; **Montrer tous les sites** annule le filtre.
- **L’icône de chaque site** est demandée au site lui-même, jamais à un service d’icônes qui apprendrait quels sites vous gardez.
- **La liste se replie sur ses icônes** quand vous voulez plus de place pour le site.

## Un site ouvert {#a-site-open}

Quand un site est ouvert, une rangée au-dessus de lui porte : retour, recharger, le nom du site, **Temps réel** quand le site est une discussion (ses notifications tout de suite), le bouton caméra tant que le site a un appel ([Les appels](#calls)), **Couper ses sons**, **Remplir l’identifiant** (depuis Bitwarden, plus bas) et le menu du site, ⋮.

## Quand un site refuse Sioul {#when-a-site-refuses}

Le service de protection de certains sites refuse le navigateur de Sioul alors que votre navigateur habituel entre : la page échoue, ou une discussion se charge puis dit qu’elle ne peut pas se connecter. Sioul le remarque et le dit une fois, dans un bandeau au-dessus du site, avec trois étapes :

- **Recharger sans le cache** : charge le site à neuf, sans ce qu’il a gardé pour démarrer plus vite.
- **Vérifier depuis Sioul** : interroge le site une fois depuis Sioul lui-même, sans son navigateur. Si le site répond, le bandeau dit qu’il refuse le moteur web de Sioul, pas votre connexion, et comment ce moteur se met à jour sur votre système : avec les mises à jour du système sous Linux, avec une version plus récente de Sioul sous Windows, sous macOS et dans un Flatpak ou une AppImage.
- **Ouvrir dans votre navigateur** : ouvre le site là, et continue de l’y ouvrir sur cet appareil jusqu’à ce que le moteur web de Sioul change ; **L’ouvrir dans Sioul** le ramène.

Les réglages de la page Sites (⚙) nomment le moteur web. Sur un téléphone, la ligne sous la barre le dit, avec **Ouvrir dans le navigateur**.

## Le menu d’un site {#a-sites-menu}

Le ⋮ du site ouvert, ou un clic droit sur n’importe quel site de la liste :

- **son type** : espaces personnels (messageries sécurisées, espaces clients), discussions, appels vidéo, réseaux sociaux, rencontres et amitié, autres sites ;
- **Ses liens** : ce à quoi le site est lié, en une chaîne ([Les liens](ties.md)) ;
- **Le garder ouvert, pour en être prévenu** : les discussions restent ouvertes par défaut ; un autre site se charge quand vous l’ouvrez pour la première fois, et ne peut dire ses nouvelles qu’à partir de là. Ce que cela coûte, caché : un site gardé ouvert continue de travailler un peu pendant que vous regardez ailleurs ou que Sioul reste dans la zone de notification (le navigateur ralentit ses minuteries, une fois par seconde, puis une fois par minute), et ses notifications arrivent ; un site non gardé ouvert est mis en sommeil une minute après que vous l’avez quitté, n’utilise plus le processeur jusqu’à votre retour, ne dit aucune nouvelle entre-temps, et se réveille aussitôt là où vous l’aviez laissé, sans se recharger. Allumez-le pour les sites dont vous attendez des nouvelles, coupez-le pour les autres ;
- **Pour** ▸ travail, vos démarches, loisirs, ou plusieurs (si vous ne dites rien, selon le type du site) ;
- **Micro, pour les appels**, **Caméra, pour les appels**, **Partage de l’écran, pour les appels** : activés pour les discussions, les appels vidéo et les sites de rencontre, coupés pour les autres jusqu’à ce que vous les activiez ;
- **Périphériques d’appel…** : la caméra, le micro et le haut-parleur des appels, pris dans la liste de votre système ;
- **Monter**, **Descendre**, **Lier à…** une tâche, une note, un contact ou un projet ;
- **Choisir un identifiant…**, dans le menu du site ouvert : n’importe quel identifiant de votre coffre Bitwarden ([plus bas](#logins-from-bitwarden)) ;
- **Nom et adresse…** : la carte du site, où chaque champ change sur place avec **Annuler** : son nom, son adresse, son type et ce à quoi il sert, puis sous **+ Détail** vos propres catégories (« Banque », « Santé »), **Ouvert pour** une personne de vos proches, pour un compte que vous ouvrez pour elle (« le compte ameli d’Odile » : il se montre sur sa page, [Vos proches](contacts.md#household)), les adresses dont le courriel annonce ses nouvelles, et ses interrupteurs (ceux de ce menu, **Ses notifications tout de suite**, **Lecture du presse-papiers**, **Le libérer après une heure caché, pour économiser la mémoire**). **Ouvrir**, sur sa barre, ouvre le site ; **Supprimer**, à son pied, le retire comme **Retirer ce site**, avec **Annuler** ;
- **Retirer ce site** : il quitte Sioul ; rien ne change sur le site lui-même.

<figure markdown="span">
  [![Le menu d’un site ouvert, de haut en bas : les six types (Espaces personnels, Discussions, Appels vidéo, Réseaux sociaux, Rencontres et amitié, Autres sites), « Discussions » coché ; Ses liens ; Le garder ouvert, pour en être prévenu ; Pour ▸ ; Micro, Caméra et Partage de l’écran, pour les appels, cochés tous les trois ; Le libérer après une heure caché, pour économiser la mémoire, non coché ; Lecture du presse-papiers, coché ; Périphériques d’appel… ; Monter ; Descendre ; Lier à… ; Copier le lien ; Nom et adresse…, le dernier visible.](../assets/screens/fr/sites-menu.png){ loading=lazy }](../assets/screens/fr/sites-menu.png "Ouvrir l’image en grand")
  <figcaption>Tout ce qui concerne un site, dans son menu.</figcaption>
</figure>

## Sur un téléphone ou une tablette {#on-a-phone-or-a-tablet}

Sur Android, la page Sites est celle de l’ordinateur : **Épingler un site**, **Sites courants ▾**, les sites de ces heures d’abord, l’entonnoir et l’ordre, l’icône de chaque site et ses nouvelles, et le menu d’un site par un appui long (son type, ce à quoi il sert, sa place dans votre ordre, **Lier à…**, **Nom et adresse…**, **Retirer ce site**). Sous le nom de chaque site, une ligne dit où il s’ouvre.

- **Dans Sioul** : un toucher ouvre le site dans un écran de Sioul, par-dessus la fenêtre, un site à la fois. Une barre fine reste en vue : retour, le nom du site et l’hôte de la page affichée (la page réellement chargée, jamais une page seulement demandée), recharger, et un menu avec **Remplir depuis Bitwarden** et **Choisir un identifiant…** (une fois votre compte Bitwarden réglé, [plus bas](#logins-from-bitwarden)), **Ouvrir dans le navigateur**, **Partager l’adresse de la page**, **Chercher dans la page** et **Fermer**. Quand la page affichée est celle d’un autre site (un fournisseur de connexion, un lien parti ailleurs), son hôte vient en premier, en gras, et le nom du site passe dessous : « depuis *votre site* ». Retour revient en arrière dans le site, puis le ferme. Une notification, un rappel, un partage, la carte de l’écran d’accueil ou l’icône de Sioul ferme le site et montre aussitôt ce que vous avez touché ; le site reste connecté, et se rouvre depuis la liste. Revenir par les applications récentes montre au contraire le site tel que vous l’avez laissé. Tourner la tablette, ou partager son écran avec une autre application, garde la page. Un message ou une question de la page s’affiche par-dessus avec l’adresse du site pour titre, et **Fermer ce site** est toujours là.
- **Connecté une fois** : tous les sites partagent une seule réserve sur cet appareil, comme sur un ordinateur ; ce qu’un site intègre d’autres sites ne garde aucun cookie, si bien qu’ils ne peuvent pas vous suivre d’un site à l’autre. Un site quitté puis rouvert est toujours connecté, même après qu’Android a fermé Sioul. Les connexions ne quittent jamais l’appareil : ni une sauvegarde ni le passage à un nouveau téléphone ne les emportent. Un site qui ne vous garde connecté que tant que sa page est ouverte redemande la connexion une fois son écran fermé.
- **Fichiers** : l’envoi d’un fichier passe par le sélecteur de fichiers d’Android, et seul un fichier qu’une autre application prête parvient au site : jamais les fichiers de Sioul ; Avant tout téléchargement, Sioul demande : le nom du fichier (vous pouvez le changer), sa taille quand le site la dit, le site d’où il vient, et où il va, **Téléchargements** ou **Un dossier que je choisis…** ; **Annuler** n’enregistre rien. Puis Sioul le récupère lui-même, avec la connexion du site : une ligne sous la barre le suit, avec **Ouvrir** une fois qu’il y est. Votre connexion ne va jamais à une autre application, ni à une autre adresse d’où le fichier serait envoyé. Un fichier qu’un site fabrique pour un formulaire, un lien valable une seule fois, ou un fichier que la page fabrique elle-même ne peuvent pas être redemandés : la ligne le dit, avec **Ouvrir dans le navigateur**.
- **Fenêtres et liens** : une fenêtre de connexion qu’un site ouvre quand vous touchez s’affiche par-dessus sa page, et s’en va une fois la connexion faite. Un lien vers un autre site, touché, s’ouvre dans votre navigateur, de même qu’un lien qui ouvre un nouvel onglet sur un autre site. Un lien que le site fait d’abord passer par sa propre adresse (comme beaucoup de messageries) reste dans Sioul : l’adresse de l’autre site s’affiche alors en gras au-dessus de la page, avec « depuis *votre site* » dessous.
- **Les identifiants de Bitwarden** : **Remplir depuis Bitwarden** remplit la page aussitôt quand votre coffre est ouvert et que le site a un seul identifiant. Sinon, la fenêtre de Sioul passe devant : la première fois dans une session, pour ouvrir votre coffre (votre mot de passe principal, puis le code d’une application ou reçu par courriel : Sioul ne peut pas demander de clé de sécurité sur Android) ; et le choix de l’identifiant, quand le site en a plusieurs ou aucun, ou quand vous avez demandé **Choisir un identifiant…**. Une fois l’identifiant choisi, le site revient, rempli ; **Annuler** le ramène sans rien remplir. La fenêtre attend votre choix dix minutes : passé ce temps, elle ferme sa fiche et le site revient sans rien de rempli, en le disant. Un identifiant n’est rempli que dans la page d’où vous l’avez demandé : si la page est passée à un autre site entre-temps, rien n’est rempli et Sioul le dit.
- **Retirer ce site** oublie aussi sa connexion sur cet appareil. Là où la vue web de l’appareil ne peut pas tout effacer pour un seul site, une ligne dit ce qui reste et comment l’effacer.
- **Dans votre navigateur, et pourquoi** : là où la vue web de l’appareil (le moteur d’Android pour les pages dans les applications) manque, est antérieure à la version 120, ou dessine les pages dans Sioul lui-même (où le plantage d’une page fermerait Sioul), un site s’ouvre dans votre navigateur, comme avant, et sa ligne dit pourquoi. Paramètres ▸ Appareils, la carte de cet appareil, dit la version de la vue web et ce qu’elle ne peut pas porter.

Ce qu’Android ne donne pas, quoi que fasse Sioul :

- **Les nouvelles d’un site** viennent de sa propre application, ou de Sioul sur un ordinateur. Un site dans Sioul ne dit rien tant que son écran est fermé ou derrière une autre application, et cette version ne recueille encore aucune de ses notifications.
- **La caméra, le micro et votre position** sont refusés ; le menu au-dessus du site dit que le site les a demandés. Vous le demander, site par site, n’est pas construit.
- **Pas de clé de sécurité, pas de clé d’accès** dans Sioul, et **pas de partage d’écran** dans un appel : cela passe par **Ouvrir dans le navigateur**, comme un site qui refuse de s’ouvrir dans une application (Sioul dit honnêtement aux sites qu’il en est une, sans le modèle de votre appareil).
- **Couper ses sons** et les couleurs plus calmes restent ceux d’un ordinateur ; les appels et les pages plus sombres dans un site ne sont pas construits sur un téléphone.

## Les notifications à votre rythme {#notifications-at-your-pace}

Les notifications de chaque site sont acceptées, puis gardées par Sioul ; le site lui-même ne les montre jamais.

- Du site devant vous : rien de plus.
- D’une discussion en **Temps réel** (sa case, dans la rangée au-dessus d’elle) : une notification sur le bureau, tout de suite, avec l’icône du site. Un clic dessus ouvre le site sur cette conversation ; le message suivant de la même conversation prend sa place ; elle s’en va après quelques minutes, un appel quand le site y met fin ; chaque message reste sur le Porche jusqu’à ce que vous ouvriez son site, dit ou non ([Ce qui vous joint](notifications.md#to-know-or-to-do)). Les notifications de chaque site viennent tout de suite de la même façon tant que **Relever les courriels chaque minute** est coché ([le Porche](porch.md#real-time)).
- **Un appel** (« appel entrant ») vient tout de suite, sauf si les sons du site sont coupés. Un appel manqué attend comme le reste.
- Tout le reste attend sur [le Porche](porch.md#above-the-lanes), sous **Sites** : une ligne par site, avec ses dernières lignes et **Ouvrir**. Ouvrir le site efface ses nouvelles.

À heures fixes (09:00, 13:00 et 18:00, sauf si vous en réglez d’autres), une seule notification, « Vos sites ont des nouvelles », rassemble les sites qui ont du nouveau depuis la précédente, avec **Ouvrir le Porche** : chaque nouvelle est nommée une fois, et attend sur le Porche jusqu’à ce que vous ouvriez son site. Elle nomme les sites de ces heures-ci dont les sons ne sont pas coupés. Trois par jour ont le plus aidé dans un essai en conditions réelles (Fitz et al. 2019).

Ces heures sont **Regroupées à**, dans Paramètres ▸ Ce qui vous joint ▸ Les notifications sur cet ordinateur ([Les heures de regroupement](notifications.md#the-gathered-times)). Une exception pour les notifications regroupées de vos sites, **Quand vous ne dormez pas**, fait venir les nouvelles de chaque site dès qu’elles arrivent, dans ces mêmes heures ; **Jamais** ne fait aucune notification regroupée.

Un site dont les heures ne sont pas venues garde ses notifications, temps réel et appels compris, jusqu’à ce qu’elles viennent.

Un courriel venu du domaine d’un site (« vous avez un nouveau message dans votre espace sécurisé ») reçoit un bouton au-dessus de lui : **Ouvrir** le site.

## Les appels {#calls}

Les discussions, les appels vidéo et les sites de rencontre ont le micro et la caméra. Un appel commence avec la caméra et le micro choisis dans **Périphériques d’appel…**, et fait passer son son par le haut-parleur choisi, dès le tout premier appel d’un site.

Tant qu’un site a un appel, un bouton caméra apparaît dans la rangée au-dessus de lui, à côté de **Couper ses sons**. Il ouvre les listes des caméras, des micros et des haut-parleurs. Un choix vaut tout de suite dans chaque appel ouvert dans Sioul, dès que le nouveau périphérique s’est ouvert, sans couper l’appel, et il reste pour les appels suivants. Les appels dans une fenêtre surgissante, ou dans un cadre d’un autre site, changent aussi. Pendant un appel, un périphérique que vous choisissez dans le menu du site lui-même reste pour cet appel ; ce menu peut encore nommer l’ancien périphérique après un changement dans Sioul.

**Celui du système** suit votre système : sous Linux, choisir un autre micro ou haut-parleur par défaut dans les réglages du son de votre bureau déplace tout de suite un appel qui utilise celui du système. Un appel sur un périphérique que vous avez nommé, dans Sioul ou dans le site, y reste.

Quand un périphérique ne peut pas s’ouvrir, parce qu’un autre programme le tient ou qu’il est débranché, la ligne au-dessus du site le dit, et l’appel garde le périphérique qu’il avait.

**Partager dans l’appel** vous laisse choisir tout un écran, une fenêtre, ou rien. Quand un site demande le micro alors qu’il est coupé, la ligne d’état le dit, avec l’endroit où l’activer. L’endroit où vous êtes n’est jamais donné à aucun site.

## Les fichiers qu’un site propose {#downloads}

Sur un ordinateur, quand un site propose un fichier (un relevé, une facture, un formulaire), une carte s’ouvre par-dessus le site, ou par-dessus la fenêtre surgissante qui l’a proposé, et demande où va le fichier. Pendant ce temps, le fichier arrive dans le dossier privé de Sioul et y attend ; il ne va nulle part ailleurs avant que vous ayez dit où, et **Annuler** le supprime.

- **Le fichier** : son nom, que vous pouvez changer ; sa taille quand le site la donne ; le site d’où il vient. Un programme (un installateur, un script) est dit comme tel, avec un mot de prudence : gardez-le seulement si vous faites confiance au site. Sioul n’en lance jamais, et n’en range jamais dans Notes, Papiers ou Courrier.
- **Où**, un endroit parmi cinq, chacun disant où il va ou pourquoi il ne peut pas prendre ce fichier :
    - **Téléchargements** : le dossier Téléchargements de votre système.
    - **Un dossier que je choisis…** : la fenêtre « Enregistrer sous » de votre système, pour le dossier et le nom.
    - **Notes** : le dossier où vont les nouvelles notes, pour ce que Notes affiche : images, PDF, sons, textes et documents bureautiques. Le fichier s’affiche dans [Notes](notes.md#pictures-pdfs-and-sounds) et se lie comme toute note.
    - **Papiers** : le dossier des papiers, et un papier créé aussitôt, avec un titre et un type devinés d’après le nom du fichier. Si vous êtes encore sur la page Sites, [sa fiche](papers.md) s’ouvre pour les corriger ; la fermer garde le papier.
    - **Courrier** : là où arrivent les scans, comme un courrier reçu ; il est lu d’ici une minute là où cet ordinateur lit les scans. Des PDF et des images seulement.
- **Enregistrer**, ou **Annuler** : ce qui est arrivé est supprimé.

Au clavier, les flèches déplacent le choix entre les endroits, et Entrée sur un endroit y enregistre.

L’endroit choisi en dernier pour un site est proposé en premier la fois suivante : les relevés d’une banque qui vont toujours dans Papiers prennent un seul appui. Plusieurs fichiers à la fois sont demandés l’un après l’autre ; trois d’un même site attendent au plus, et un site qui propose sans cesse des fichiers peut être refusé en entier, jusqu’à ce que vous le fermiez ou le rechargiez. Un fichier proposé pendant que vous êtes sur une autre page attend dans Sites, et la ligne d’état le dit.

Pendant qu’un fichier arrive, la ligne d’état le dit. Une fois là, une notification le nomme, avec **Ouvrir** et **Afficher dans son dossier** pour les dossiers de votre système ; pour Notes, Papiers et Courrier, elle l’ouvre là, dans Sioul. Un fichier qui échoue ou s’interrompt a sa notification aussi, et rien d’à moitié écrit ne reste nulle part. Un endroit qui ne peut pas prendre un fichier une fois arrivé (un disque plein, un dossier fermé) redemande où il va. Un nom déjà pris reçoit un numéro (« relevé (2).pdf ») : aucun fichier n’est jamais remplacé.

<!-- colour: the sites' colours (docs/colour.md). -->
## Les couleurs {#colours}

Un écran plus large que sRGB, comme en ont beaucoup d’ordinateurs portables pour la photo et certains moniteurs, rend les couleurs des sites plus criardes que leurs auteurs ne l’ont voulu : un vert sort plus saturé, un rouge plus éclatant. Sur un ordinateur, Sioul montre chaque site dans les couleurs propres à votre écran, lues dans son profil de couleurs, et peut adoucir encore les couleurs vives.

- **Couleurs adaptées à l’écran**, dans le ⚙ de cette page (sous la liste des sites, après **Sites courants**) : activé tant que vous ne le désactivez pas. Sous Linux avec X11, Sioul convertit les sites vers le profil que votre bureau publie pour chaque écran (avec colord, `xiccd` ou le service de couleurs de KDE), et suit une fenêtre qui passe sur un autre écran. Sous Wayland et sous macOS, votre bureau adapte lui-même les couleurs, et Sioul le laisse faire, pour que rien ne soit converti deux fois. Le réglage dit lequel.
- **Couleurs plus calmes sur les sites**, juste dessous : Non, Un peu, Davantage, Noir et blanc. Les couleurs vives sont adoucies, leur clarté et leur teinte gardées ; les gris, les teintes douces et les visages bougent à peine. **Noir et blanc** retire toutes les couleurs, la clarté gardée, sur les sites, la page d’un signet et le HTML d’un message. Cela marche sur tout ordinateur, avec ou sans profil.
- Les deux changent aussitôt tous les sites ouverts, leurs fenêtres surgissantes aussi, sans rien recharger. La fenêtre de Sioul autour des sites garde ses couleurs.

## Les clés de sécurité {#security-keys}

Quand un site demande votre clé de sécurité (une YubiKey ou une autre clé FIDO2, pour se connecter à GitHub, Google ou Proton), la boîte de dialogue propre à Sioul nomme le site qui la demande, vous laisse choisir parmi les comptes de la clé quand elle en garde plusieurs, demande son code PIN quand elle en a un (ou un nouveau, quand la clé le demande), dit quand la toucher, et dit en mots simples pourquoi cela a échoué (clé non enregistrée, code PIN bloqué, trop tard), avec **Réessayer**. Les clés d’accès gardées sur la clé fonctionnent. Celles gardées dans un téléphone ou dans le système ne fonctionnent pas, sous Linux et macOS ; sous Windows, la boîte de dialogue de Windows prend la clé.

## Les identifiants de Bitwarden {#logins-from-bitwarden}

Sioul remplit les identifiants depuis votre coffre Bitwarden, lu par Sioul lui-même : rien d’autre à installer.

1. Dans Comptes ▸ Vos comptes, tout en haut, sous **Gestionnaire de mots de passe** ([Comptes](accounts.md#your-password-manager)) : l’adresse de votre compte Bitwarden, et son serveur quand ce n’est pas bitwarden.com (bitwarden.eu, ou le vôtre, Vaultwarden aussi), puis **Ajouter votre compte Bitwarden**. Il se règle une seule fois, pour toute l’application, sur cette seule fiche ; un identifiant demandé ici avant cela le dit, avec **Ajouter votre compte Bitwarden**, qui ouvre la fiche.
2. Sur la page de connexion d’un site, **Remplir l’identifiant** (sur un téléphone, **Remplir depuis Bitwarden** dans le menu au-dessus du site : [Sur un téléphone ou une tablette](#on-a-phone-or-a-tablet)).
3. La première fois dans une session, ouvrez le coffre : avec **votre clé de sécurité** seule (quand Bitwarden la connaît comme clé d’accès utilisée pour le chiffrement), ou avec votre mot de passe principal, puis la deuxième étape que demande votre compte (une clé de sécurité, le code d’une application d’authentification, un code par courriel, le code d’une YubiKey, un code de récupération). Duo ne peut pas servir ici. Le coffre reste ensuite ouvert jusqu’à ce que vous le verrouilliez, qu’il soit resté sans usage le temps que vous avez choisi, ou que Sioul se ferme.
4. Pour le verrouiller, dans la même fiche : **Bitwarden sur cet appareil** dit s’il est ouvert, avec **Verrouiller**, ou verrouillé, avec **Déverrouiller** ; **Verrouiller Bitwarden** le verrouille après un temps sans usage (l’ouvrir, un identifiant cherché ou rempli), de cinq minutes à quatre heures, comme les applications de Bitwarden. Tant que vous n’avez pas choisi, il reste ouvert jusqu’à la fermeture de Sioul.

Sioul remplit tout de suite l’identifiant fait pour l’adresse même qui est devant vous (le même hôte, avec ou sans « www. »), quand c’est le seul du site, ou l’identifiant que vous avez choisi en dernier à cette adresse. Quand un site a plusieurs identifiants, ou aucun, ou que son seul identifiant a été fait pour une autre adresse du même site, la liste de vos identifiants s’ouvre ; une fois choisi là, cet identifiant est rempli tout de suite à cette adresse la fois suivante. **Choisir un identifiant…**, dans le menu du site ouvert (⋮), ouvre la liste à tout moment. Sa première ligne dit dans quel site l’identifiant sera rempli. Un identifiant fait pour une autre adresse n’est rempli que si vous le choisissez, et la liste dit pour quelle adresse il a été fait, pour qu’un site qui en imite un autre se remarque. Deux champs trouvent les identifiants, chacun facultatif, les deux ensemble quand les deux sont remplis :

- **Site** : le domaine du site pour commencer, sa propre adresse en premier. Changez-le pour une connexion sur un autre site (accounts.google.com, pour un site qui se connecte avec Google), ou tapez des mots : « ameli » trouve ameli.fr et assure.ameli.fr, pas camelia.com ; un identifiant sans site se trouve par son nom. Jamais par un nom d’utilisateur : « gmail » trouve les identifiants de Gmail, pas tous ceux qui ont une adresse Gmail.
- **Nom d’utilisateur** : n’importe quelle partie, seul ou avec un site.

L’identifiant choisi en dernier sur un site vient en premier la fois suivante, son domaine dans Site quand il a été fait pour un autre. Tab passe d’un champ à l’autre, Entrée prend le premier identifiant (ou celui où vous êtes allé avec les flèches), Échap ferme.

Pour le mot de passe d’un compte de courriel (**Mot de passe…** ▸ **Depuis Bitwarden…**, dans la page Comptes), Nom d’utilisateur porte le nom avec lequel le compte se connecte (son adresse, le plus souvent) et Site est vide au départ : l’adresse d’un serveur de courriel (imap.gmail.com) est rarement celle où votre fournisseur garde l’identifiant (accounts.google.com). Les identifiants faits pour le domaine même de l’adresse sont listés aussi, quel que soit leur nom d’utilisateur : l’identifiant de votre fournisseur gardé sous un numéro de client ou une autre adresse est trouvé quand même, après ceux dont le nom d’utilisateur est l’adresse. Un téléphone prend les mots de passe de cette façon aussi ; son coffre s’ouvre avec votre mot de passe principal et un code, car Sioul ne peut pas demander de clé de sécurité sur Android ([Comptes](accounts.md#your-password-manager)).

Sur une page qui demande un code à usage unique, **Remplir l’identifiant** écrit le code que donne en ce moment le secret gardé dans votre coffre.

Votre mot de passe principal et vos clés ne sont jamais gardés. Les identifiants restent en mémoire tant que le coffre est ouvert, et la quittent quand il se verrouille. Rien n’est jamais écrit dans votre coffre.

## Où c’est gardé {#where-it-is-kept}

L’adresse et les choix de chaque site sont dans les réglages de Sioul. Les cookies et les fichiers des sites vivent dans un profil de navigateur propre à Sioul, à part de votre navigateur habituel. Leurs notifications attendent dans le dossier d’état de Sioul jusqu’à ce que vous regardiez.

Quand Sioul se ferme, il ferme chaque site comme un navigateur ferme ses onglets : un site qui garde votre connexion dans la page ouverte, comme Discord, la retrouve la fois suivante.

## Pour aller plus loin {#going-further}

- **Ce à quoi sert un site** (⋮ ▸ **Pour** : travail, vos démarches, loisirs, ou plusieurs) décide des heures où il vient en avant ([Les heures](hours.md)). Si vous ne dites rien, il suit son type : les messageries sécurisées sont vos démarches ; les discussions, les réseaux sociaux et les rencontres sont des loisirs.
- **Les personnes de vos listes** : quand la notification d’une discussion nomme quelqu’un que vos contacts connaissent, la ligne de cette personne dans [Ce qui vous joint](notifications.md#by-person) peut la retenir plus longtemps, jamais moins : les notifications de discussion d’une personne bloquée ne viennent jamais.
- **Une limite par jour pour les discussions**, sur la page [Santé](health.md#chats) : une fois les minutes choisies écoulées, les discussions sont couvertes et silencieuses pendant le temps choisi.
- **Lier à…** lie un site à une tâche, une note, un contact ou un projet ; le lien ouvre le site.
- **Les fenêtres surgissantes**, comme une fenêtre de connexion ou celle d’un appel, s’ouvrent dans une fenêtre à elles, avec les droits du site qui les a ouvertes.
- **Un seul profil pour tous les sites** : chaque site garde sa propre connexion, mais deux comptes du même service (deux numéros WhatsApp) ne peuvent pas être ouverts côte à côte.
- **Vos sites épinglés voyagent avec vos réglages**, chaque site à part : deux sites épinglés sur deux appareils au même moment restent tous les deux. Tant que l’un de vos appareils tourne encore sur un Sioul plus ancien, ils voyagent en une seule liste, et seule la liste la plus récente est gardée ([Des appareils sur des versions différentes de Sioul](sharing.md#devices-on-different-versions)).
- **Votre propre liste de sites courants** : la liste est un simple fichier (`sites.json`) que chacun peut corriger sans reconstruire Sioul ; une copie dans `~/.local/share/sioul/presets/` est prise quand elle est plus récente que celle de Sioul. Voir [les notes des développeurs, « Presets » (en anglais)](https://sioul.aurelienpierre.com/dev/sites.html#presets).
- **Les limites** : se connecter avec Google à l’intérieur d’un site peut être refusé, car Google bloque les connexions dans les navigateurs qu’il prend pour des navigateurs intégrés ; un appel ne peut pas passer en plein écran. Ce qui a été essayé, et avec quels sites : [Fonctionne avec](compatibility.md#sites).

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

Les organismes qui ont mis leurs messages sur leur propre site ont reporté sur les personnes le travail de les suivre : un espace personnel non consulté à temps expose à une « rupture des droits » (Défenseur des droits 2022), et se souvenir de mots de passe et recopier des codes est « une charge très lourde, voire impossible » pour certaines personnes (WCAG 2.2, critère 3.3.8). Chaque site se connecte donc une fois, Bitwarden remplit sa connexion quand vous le demandez, et ses nouvelles attendent vos heures, dites en une ligne sur le Porche.

Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constat 37.

## Comparé à d’autres applications {#compared-with-other-apps}

**Des notifications pour vos heures, et les organismes prêts à épingler.** Les applications qui réunissent des services web dans une fenêtre, et un navigateur avec des conteneurs, comparés. Aucune autre documentation ne décrit des notifications retenues jusqu’à vos heures puis données ensemble à heures fixes : Ferdium et Rambox les coupent selon un horaire, Wavebox pendant un temps fixé. Sioul a les espaces sécurisés des banques, des assurances et des organismes publics prêts à épingler pour la France, le Canada et les États-Unis ; il remplit les identifiants de Bitwarden sans rien à installer ; sa propre boîte de dialogue demande le code PIN d’une clé de sécurité sous Linux, là où Electron, sur lequel Ferdium et Rambox sont construits, refuse une telle demande ; et il garde vos sites à jour entre vos ordinateurs sans compte chez une entreprise. D’autres font plus ailleurs : ils ouvrent deux comptes d’un même service côte à côte, prennent les extensions de navigateur et les bloqueurs de publicité, et sur Android Sioul montre vos sites sans leurs notifications.

En octobre 2026, d’après la documentation de chaque application.

✓ documenté ; **en partie**, avec une note ; ✗ introuvable dans la documentation de l’application (pour Sioul : pas fait) ; ? pas confirmé ; — sans objet. La colonne de Sioul a été vérifiée dans son code.

=== "Au quotidien"

    | | Sioul | Ferdium | Rambox | Shift | Wavebox | Firefox + conteneurs |
    |---|---|---|---|---|---|---|
    | Notifications retenues pour vos heures, puis données ensemble à heures fixes | ✓ | en partie¹ | en partie² | ✗³ | en partie⁴ | ? |
    | Les espaces sécurisés des banques, des assurances et des organismes publics, prêts à épingler | ✓⁵ | ✗⁶ | ✗⁶ | ? | ? | — |
    | Une liste toute faite de services à épingler | ✓⁷ | ✓⁷ | ✓⁷ | ✓⁷ | ✓⁷ | — |
    | Micro, caméra et partage de l’écran permis site par site | ✓ | en partie⁸ | en partie⁸ | ✓ | ✓⁹ | ✓ |
    | Deux comptes d’un même service, côte à côte | ✗¹⁰ | ✓ | ✓¹¹ | ✓ | ✓ | ✓ |
    | Extensions de navigateur, blocage des publicités | ✗ | ✗ | ✓¹¹ | ✓ | ✓¹² | ✓ |
    | Sur Android | en partie¹³ | ✗ | ✗ | ✗ | ✗ | en partie¹⁴ |

    1. Une plage « ne pas déranger » chaque jour, d’une heure à une autre ; pas de regroupement à heures fixes.
    2. Des heures de travail pour chaque espace de travail, en dehors desquelles ses notifications sont coupées, et un mode Focus ; pas de regroupement à heures fixes.
    3. Des notifications permises ou bloquées application par application.
    4. Un mode Focus pendant un temps fixé, par groupe d’applications.
    5. Pour la France, le Canada (avec le Québec) et les États-Unis ; ailleurs, ajoutez les vôtres à la main.
    6. Aucun parmi ses services tout faits ; n’importe quel site peut s’ajouter à la main.
    7. Sioul environ 400 ; Ferdium 441 et Rambox 782, comptés dans leurs listes ; Wavebox plus de 2 500 et Shift 4 500, d’après eux.
    8. Les notifications et le son service par service, mais pas de réglage de la caméra ni du micro service par service (Rambox les permet pour toute l’application, dans les réglages du système).
    9. La caméra et le micro, site par site.
    10. Un seul profil de navigateur garde tous les sites : chacun garde sa propre connexion, mais pas deux comptes du même service.
    11. Avec la formule Pro.
    12. N’importe quelle extension de Chrome ; pas de bloqueur de publicité à lui.
    13. Vos sites, ajoutés et modifiés là aussi, s’ouvrent dans Sioul là où la vue web de l’appareil peut les porter, sinon dans son navigateur ; sans leurs notifications, ni clé de sécurité, ni caméra, ni micro pour l’instant.
    14. Firefox tourne sous Android et iOS ; ses conteneurs non.

=== "Technique"

    | | Sioul | Ferdium | Rambox | Shift | Wavebox | Firefox + conteneurs |
    |---|---|---|---|---|---|---|
    | Une clé de sécurité (FIDO2) avec son code PIN, dans les sites | ✓¹ | en partie² | en partie³ | en partie⁴ | ✓⁵ | ✓⁶ |
    | Identifiants remplis depuis Bitwarden | ✓⁷ | ✗⁸ | ✓⁹ | ✓¹⁰ | ✓¹⁰ | ✓¹⁰ |
    | Vos sites sur vos autres ordinateurs, sans compte chez une entreprise | ✓¹¹ | ✓¹² | ✗¹³ | ✗¹³ | ✗¹³ | ✗¹⁴ |
    | Logiciel libre | ✓ GPL-3.0+ | ✓ Apache-2.0 | ✗ | ✗ | ✗ | ✓ MPL-2.0 |

    1. La boîte de dialogue propre à Sioul sous Linux et macOS, avec le code PIN de la clé ; sous Windows, la boîte de dialogue de Windows. Attendu avec GitHub, Google, Proton et Bitwarden ([Fonctionne avec](compatibility.md#sites)).
    2. Electron, sur lequel Ferdium est construit, refuse une demande quand la clé demande son code PIN. Ferdium a ajouté une autre bibliothèque pour les clés d’accès sous Linux dans sa version 7.2.0 ; un signalement ouvert dit qu’une clé FIDO2 ne connecte pas à Microsoft Teams là.
    3. Son aide dit que les clés de sécurité marchent sous Windows, pas entièrement sous macOS ni sur certains systèmes Linux.
    4. Pour l’authentification unique, sous Windows seulement ; décrite comme ne marchant pas en deuxième étape.
    5. « Exactement comme dans n’importe quel autre navigateur » ; le code PIN de la clé n’est pas mentionné.
    6. Les clés FIDO2 USB sous macOS et Linux depuis Firefox 114, avec leur code PIN.
    7. Lu par Sioul lui-même, rien à installer, jamais écrit ; le coffre s’ouvre aussi avec votre seule clé de sécurité.
    8. Ses responsables l’ont refusé comme hors de son but.
    9. Par l’extension de Bitwarden, avec la formule Pro.
    10. Par l’extension de Bitwarden.
    11. Scellés, à travers un dossier que transporte votre propre application de synchronisation.
    12. Avec le serveur de Ferdium, que vous faites tourner vous-même.
    13. Avec un compte chez Rambox, Shift ou Wavebox.
    14. Avec un compte Mozilla.

**Les autres applications.** Franz (Windows, macOS, Linux) marche comme Ferdium et Rambox : chaque service dans un conteneur à lui, environ 75 services tout faits, le remplissage par 1Password avec sa formule Pro, un interrupteur qui coupe tous les services, et pas d’heures pour les notifications. Station n’a plus de site pour son produit ; sa dernière version stable date du 1er décembre 2024. Choisir la caméra, le micro et le haut-parleur des appels, et les changer pendant un appel, ce que fait Sioul, est laissé hors des tableaux : la documentation des autres applications ne dit pas comment elles le font.

??? info "Sources (en anglais)"
    - Ferdium : sa page d’accueil, <https://ferdium.org/>, lu le 8 octobre 2026.
    - Ferdium : questions et réponses, <https://ferdium.org/faq>, lu le 8 octobre 2026.
    - Ferdium : les chaînes anglaises de son interface (version 7.2.3), <https://github.com/ferdium/ferdium-app/blob/develop/src/i18n/locales/en-US.json>, lu le 8 octobre 2026.
    - Ferdium : ses services tout faits (recettes), <https://github.com/ferdium/ferdium-recipes/tree/main/recipes>, lu le 8 octobre 2026.
    - Ferdium : la version 7.2.0, <https://github.com/ferdium/ferdium-app/releases/tag/v7.2.0>, lu le 8 octobre 2026.
    - Ferdium : ticket 2539, une clé FIDO2 et Microsoft Teams sous Linux, <https://github.com/ferdium/ferdium-app/issues/2539>, lu le 8 octobre 2026.
    - Ferdium : ticket 1468, Bitwarden, refusé comme hors de son but, <https://github.com/ferdium/ferdium-app/issues/1468>, lu le 8 octobre 2026.
    - Ferdium : ticket 135, les extensions de navigateur, <https://github.com/ferdium/ferdium-app/issues/135>, lu le 8 octobre 2026.
    - Ferdium : son serveur, <https://github.com/ferdium/ferdium-server>, lu le 8 octobre 2026.
    - Ferdium : son code et sa licence, <https://github.com/ferdium/ferdium-app>, lu le 8 octobre 2026.
    - Electron : demande de fusion 54355, une demande WebAuthn annulée quand la clé demande son code PIN (fusionnée le 25 septembre 2026), <https://github.com/electron/electron/pull/54355>, lu le 8 octobre 2026.
    - Rambox : les fonctions, <https://rambox.app/features/>, lu le 8 octobre 2026.
    - Rambox : les prix, <https://rambox.app/pricing/>, lu le 8 octobre 2026.
    - Rambox : sa liste d’applications, <https://rambox.app/apps/>, lu le 8 octobre 2026.
    - Aide de Rambox : profils et sessions, <https://support.rambox.app/support/solutions/articles/42000094794-profiles-session-management>, lu le 8 octobre 2026.
    - Aide de Rambox : les espaces de travail, <https://support.rambox.app/support/solutions/articles/42000027659-how-to-create-and-configure-workspaces->, lu le 8 octobre 2026.
    - Aide de Rambox : le mode Focus, <https://support.rambox.app/support/solutions/articles/42000027999-focus-mode>, lu le 8 octobre 2026.
    - Aide de Rambox : clés d’accès et authentification à deux facteurs, <https://support.rambox.app/support/solutions/articles/42000110024-passkeys-and-two-factor-authentication-2fa-doesn-t-work->, lu le 8 octobre 2026.
    - Aide de Rambox : les extensions, <https://support.rambox.app/support/solutions/articles/42000092789-extensions-how-to-add-and-configure-them>, lu le 8 octobre 2026.
    - Aide de Rambox : partager sa caméra, son micro ou son écran, <https://support.rambox.app/support/solutions/articles/42000093043-issues-sharing-your-camera-microphone-or-screen->, lu le 8 octobre 2026.
    - Rambox : questions et réponses, <https://rambox.app/faqs/>, lu le 8 octobre 2026.
    - Aide de Rambox : comment marche Rambox, <https://support.rambox.app/support/solutions/articles/42000081279-how-does-rambox-work->, lu le 8 octobre 2026.
    - Rambox : son contrat de licence, <https://rambox.app/eula/>, lu le 8 octobre 2026.
    - Aide de Shift : cookies et partitions, <https://support.shift.com/hc/en-us/articles/39174004970004-How-Cookies-and-Partitions-are-Handled-in-Shift>, lu le 8 octobre 2026.
    - Aide de Shift : plusieurs comptes, <https://support.shift.com/hc/en-us/articles/39236976528916-How-to-Log-Into-Multiple-Accounts-in-Shift>, lu le 8 octobre 2026.
    - Shift : ses applications, <https://shift.com/apps/>, lu le 8 octobre 2026.
    - Aide de Shift : les notifications, <https://support.shift.com/hc/en-us/articles/39195849411220-Managing-notifications-in-Shift-Browser>, lu le 8 octobre 2026.
    - Aide de Shift : authentification à deux facteurs et authentification unique, <https://support.shift.com/hc/en-us/articles/39170248336020-Using-2FA-and-SSO-in-Shift>, lu le 8 octobre 2026.
    - Aide de Shift : les extensions, <https://support.shift.com/hc/en-us/articles/28587706143252-How-to-add-extensions-in-Shift>, lu le 8 octobre 2026.
    - Aide de Shift : le module Blocker, <https://support.shift.com/hc/en-us/articles/45561439081748-All-about-Shift-Browser-s-Blocker-Add-on>, lu le 8 octobre 2026.
    - Aide de Shift : les permissions de la caméra, du micro et du partage de l’écran, <https://support.shift.com/hc/en-us/articles/39167776055316-How-to-Fix-Camera-Microphone-and-Screen-Sharing-Permissions>, lu le 8 octobre 2026.
    - Aide de Shift : les réglages de synchronisation, <https://support.shift.com/hc/en-us/articles/35017689014676-How-to-manage-your-Sync-settings-in-Shift-Browser>, lu le 8 octobre 2026.
    - Aide de Shift : sur un téléphone ou une tablette, <https://support.shift.com/hc/en-us/articles/38736611711380-Is-Shift-available-on-mobile-or-tablet>, lu le 8 octobre 2026.
    - Shift : les prix, <https://shift.com/pricing/>, lu le 8 octobre 2026.
    - Wavebox : les fonctions, <https://wavebox.io/features>, lu le 8 octobre 2026.
    - Wavebox : les prix, <https://wavebox.io/pricing>, lu le 8 octobre 2026.
    - Wavebox : le mode Focus, <https://hub.wavebox.io/focus-mode/>, lu le 8 octobre 2026.
    - Wavebox : les clés d’accès, <https://hub.wavebox.io/passkeys/>, lu le 8 octobre 2026.
    - Wavebox : les gestionnaires de mots de passe, <https://hub.wavebox.io/password-manager/>, lu le 8 octobre 2026.
    - Wavebox : les permissions du micro et de la caméra, <https://hub.wavebox.io/microphone-camera-permissions/>, lu le 8 octobre 2026.
    - Wavebox : la synchronisation du profil, <https://hub.wavebox.io/profile-sync/>, lu le 8 octobre 2026.
    - Wavebox : le bloqueur de publicités, <https://hub.wavebox.io/ad-blocker/>, lu le 8 octobre 2026.
    - Wavebox : le téléchargement, <https://wavebox.io/download>, lu le 8 octobre 2026.
    - Wavebox : son ancien dépôt, sans fichier de licence, <https://github.com/wavebox/waveboxapp>, lu le 8 octobre 2026.
    - Firefox Multi-Account Containers : la page du module, <https://addons.mozilla.org/en-US/firefox/addon/multi-account-containers/>, lu le 8 octobre 2026.
    - Firefox Multi-Account Containers : ses détails par l’API des modules, <https://addons.mozilla.org/api/v5/addons/addon/multi-account-containers/>, lu le 8 octobre 2026.
    - Firefox : les politiques d’entreprise, les permissions, <https://github.com/mozilla/policy-templates/blob/master/docs/index.md>, lu le 8 octobre 2026.
    - Firefox 114 : les notes de version (clés FIDO2 par USB), <https://www.firefox.com/en-US/firefox/114.0/releasenotes/>, lu le 8 octobre 2026.
    - Bitwarden pour Firefox : la page du module, <https://addons.mozilla.org/en-US/firefox/addon/bitwarden-password-manager/>, lu le 8 octobre 2026.
    - Firefox Multi-Account Containers : ses chaînes anglaises, <https://github.com/mozilla-l10n/multi-account-containers-l10n/blob/main/en/messages.json>, lu le 8 octobre 2026.
    - Firefox : sous Android et iOS, <https://www.mozilla.org/en-US/firefox/browsers/mobile/>, lu le 8 octobre 2026.
    - Mozilla : les licences, <https://www.mozilla.org/en-US/foundation/licensing/>, lu le 8 octobre 2026.
    - Firefox : les fonctions, <https://www.mozilla.org/en-US/firefox/features/>, lu le 8 octobre 2026.
    - Franz : sa page d’accueil, <https://meetfranz.com/>, lu le 8 octobre 2026.
    - Franz : les prix, <https://meetfranz.com/pricing>, lu le 8 octobre 2026.
    - Franz : les fonctions, <https://meetfranz.com/features>, lu le 8 octobre 2026.
    - Franz : son dépôt (Franz 5), <https://github.com/meetfranz/franz>, lu le 8 octobre 2026.
    - Station : ses versions, <https://github.com/getstation/desktop-app/releases>, lu le 8 octobre 2026.
    - Station : son dépôt, <https://github.com/getstation/desktop-app>, lu le 8 octobre 2026.

## Côté technique {#for-technical-readers}

- **Le navigateur** : Qt WebEngine (Chromium). Chaque site vit dans un seul profil persistant propre à Sioul, `sioul-sites`, à part de votre navigateur habituel : ses cookies gardés, un cache disque de 512 Mo au plus, ses permissions enregistrées. Sioul ne pose pas de filtre de cookies à lui. L’agent utilisateur et les indications du client (« client hints ») taisent le nom de Qt, car certaines discussions et la connexion de Google refusent les navigateurs qu’elles prennent pour des navigateurs intégrés.
- **Les permissions** : les notifications sont accordées à chaque site et recueillies par Sioul ; le presse-papiers, en lecture et en écriture, est accordé sauf si ⋮ ▸ **Lecture du presse-papiers** du site est coupé (allumé au départ), car Qt WebEngine ne demande qu’une permission pour les deux : coupé, le site ne peut ni lire ce que vous avez copié ailleurs, ni copier depuis sa page ; sur un ordinateur, ⋮ ▸ **Le libérer après une heure caché, pour économiser la mémoire** (coupé au départ ; pas proposé pour un site gardé ouvert pour en avoir des nouvelles) libère la page d’un site resté caché une heure, et elle se recharge quand vous l’ouvrez, en redemandant peut-être votre connexion ; le micro, la caméra et la capture de l’écran suivent les interrupteurs du site, et une demande faite quand ils sont coupés est refusée et dite dans la ligne d’état ; tout le reste (la position, les polices de l’ordinateur, le verrouillage du pointeur) est refusé.
- **Les adresses** : un site ne s’épingle qu’à une adresse `https://` : Sioul refuse toute autre, car la connexion à un site ne doit jamais circuler en clair.
- **Les clés de sécurité** : WebAuthn par la propre demande de Qt WebEngine (le code FIDO de Chromium, par USB HID). Sous Linux, cela marche avec un Qt WebEngine construit avec udev et les règles de systemd pour les clés, sans règle à ajouter ; le Flatpak a besoin de `--device=all`. Un script d’une ligne retire `PublicKeyCredential.getClientCapabilities()` de chaque page, car Qt 6.10 et 6.11 n’y répondent jamais (QTBUG-149575) et les sites attendraient sans fin. Sous Windows, la boîte de dialogue de Windows prend la clé.
- **Les couleurs** : l’image de chaque site passe par un shader qui cherche chaque pixel dans une table faite pour l’écran : 33 × 33 × 33 entrées des valeurs linéaires de l’écran, puis sa courbe de tons en 1 024 entrées, en demi-flottants, faites avec Little CMS d’après le profil ICC de l’écran (les atomes X11 `_ICC_PROFILE`, attribués aux écrans grâce à colord) ; les couleurs plus calmes limitent doucement la chroma en OKLCh avant cela. À un code 8 bits près de la transformation de Little CMS elle-même. Le détail : [colour.md](https://sioul.aurelienpierre.com/dev/colour.html).
- **Les périphériques d’appel** : un script tourne dans chaque page et chaque cadre d’un site. Pour chaque appel, il donne à la page une piste relais pour sa caméra et une pour son micro (le `MediaStreamTrackGenerator` de Chromium, nourri par le vrai périphérique au travers d’un `MediaStreamTrackProcessor`). Un changement remplace ce qui nourrit le relais, jamais les pistes de l’appel lui-même : le bouton muet du site, son indicateur de voix, ses effets et le raccrochage marchent toujours. Les périphériques sont demandés par leur nom, puisque les identifiants du navigateur sont propres à chaque site. Avant qu’un site ait eu droit à un périphérique, il n’en connaît pas les noms : l’appel passe au périphérique choisi juste après cette première permission, avant que la page le voie. Le haut-parleur est donné, par `setSinkId`, à chaque élément et chaque contexte audio par lesquels la page joue un son. Un site qui n’a droit ni au micro ni à la caméra ne reçoit jamais les noms. C’est vérifié avec les faux périphériques de Chromium, dans un bac à sable où aucune vraie caméra et aucun vrai micro ne peuvent s’ouvrir.
- **Les fichiers proposés** : chaque demande de Qt WebEngine est acceptée aussitôt dans un dossier à elle du cache de Sioul (`~/.cache/sioul/downloads/`, à vous seul), sous son nom fait d’un seul nom de fichier simple : pas de séparateur, pas de « .. », pas de point au début, aucun caractère qu’un système de fichiers refuse, aucune marque qui retourne le texte de droite à gauche, aucun remplissage invisible, 120 caractères au plus, son extension gardée (et celle de son type quand il n’en avait pas). Il y attend votre réponse, jamais au-delà de ses limites (trois par site, 1 Go, 200 Mo laissés libres), et tout le dossier est vidé au démarrage de Sioul ; quitter annule ce qui arrive encore. Le moteur du navigateur commence lui-même chaque téléchargement comme un fichier caché de votre dossier Téléchargements, un instant (des millisecondes ; jusqu’à une demi-seconde quand un gros fichier vient de la même machine), puis le passe à Sioul : Sioul ne peut pas l’empêcher, et ne balaie jamais ce dossier, puisque d’autres navigateurs nomment leurs fichiers cachés de la même façon ; après un plantage ou une coupure de courant pendant cet instant, un tel fichier caché peut y rester. Placé, un fichier est vérifié par votre antivirus quand il y en a un, écrit à côté de sa place sous un nom caché, synchronisé, puis nommé par un lien qui échoue quand le nom est pris (ou créé neuf là où les liens ne se font pas), si bien qu’aucun fichier n’est jamais remplacé ; il reçoit la marque que votre système donne aux fichiers venus d’Internet. Quand il n’y a pas d’antivirus, ou que le fichier est plus gros que ce qu’il examine, la ligne d’état et la notification disent qu’il n’a pas été vérifié, et pourquoi. Papiers et Courrier le prennent par leurs propres entrées. La page d’une demande est lue une fois, quand elle est proposée. L’endroit choisi en dernier pour chaque site est gardé sur cet ordinateur, dans `~/.local/state/sioul/downloads.toml`. La fenêtre « Enregistrer sous » de votre système peut demander « Remplacer ? » d’elle-même : Sioul donne quand même un numéro au nom.
- **Les icônes** : le `<link rel="icon">` du site lui-même, le plus grand, sinon `/favicon.ico`, par HTTPS seulement, redirections comprises ; gardées une semaine dans `~/.cache/sioul/favicons/`.
- **Les notifications** : gardées dans `~/.local/state/sioul/site-notices.toml`, les 200 plus récentes, 300 caractères chacune ; ce qui vous joint et quand suit [Ce qui vous joint, et quand](notifications.md).
- **Bitwarden, comme le font ses propres clients** : la clé principale est faite à partir de votre mot de passe principal par PBKDF2-SHA256 ou Argon2id, comme le dit votre compte, les réglages du serveur tenus dans les bornes de Bitwarden lui-même (PBKDF2, de 5 000 à 2 000 000 d’itérations ; Argon2id, au moins 2 passes, de 16 à 1 024 Mio, de 1 à 16 voies), pour qu’un serveur ne puisse pas rendre votre mot de passe moins cher à deviner. La connexion envoie une empreinte du mot de passe, jamais le mot de passe. La clé de l’utilisateur s’ouvre par des clés étirées par HKDF ; chaque élément AES-256-CBC est vérifié par son HMAC-SHA256 avant que quoi que ce soit soit déchiffré, et les éléments des comptes plus récents sont lus aussi (COSE : XChaCha20-Poly1305, AES-256-GCM) ; la clé d’une organisation passe par votre clé RSA (RSA-OAEP).
- **Votre seule clé de sécurité** ouvre le coffre par l’extension PRF de WebAuthn, salée comme les applications de Bitwarden la salent, qui ouvre la clé que Bitwarden garde pour cette clé d’accès ; la clé d’accès d’un autre compte Bitwarden est refusée. En deuxième étape, la clé répond à la propre page de clé de sécurité de Bitwarden, tenue invisible dans la boîte de dialogue, car une clé ne signe que pour l’adresse du coffre lui-même. Les codes à usage unique suivent RFC 6238 (SHA-1, SHA-256, SHA-512, et les cinq caractères de Steam).
- **Ce qui part vers Bitwarden** : HTTPS seulement, et seulement la version du serveur, la préconnexion, la connexion, les options de la clé d’accès, le code par courriel quand vous choisissez cette étape, et le coffre lui-même (`/sync`). Rien n’écrit dans le coffre. Le mot de passe principal et les clés vivent en mémoire et sont effacés une fois lâchés ; le trousseau ne garde que le jeton « se souvenir de cet appareil » ; l’identifiant choisi en dernier pour chaque site est gardé par l’identifiant de son élément, sans aucun secret.
- **Le remplissage** : l’identifiant passe comme des données dans un court script, jamais comme du code, et s’écrit dans le champ du mot de passe de la page et dans le champ du nom qui le précède, comme le ferait la frappe, ou dans le champ du code à usage unique. Un identifiant n’est rempli tout de suite que s’il est le seul du site et qu’il est fait pour l’adresse même de la page (son hôte et son port, avec ou sans « www. »), ou que vous l’y avez choisi en dernier. La page vérifie elle-même sa propre adresse avant que rien ne soit écrit : une page passée à un autre site entre-temps ne reçoit rien.
