
# Les courriels {#mail}

## En bref {#in-short}

La page Courriels garde tous vos courriels, de chaque adresse, pour quand vous choisissez de regarder ; ce qui est nouveau attend d’abord sur [le Porche](porch.md). Sioul vérifie lui-même chaque courriel à son arrivée, et vous dit avant que vous le lisiez s’il vient vraiment de l’adresse qu’il affiche. Rien dans un courriel ne se charge ni ne s’exécute, et une pièce jointe passe par l’antivirus de votre système, quand il en a un, avant de s’ouvrir. Vous écrivez en texte simple, en Markdown si vous le voulez, et tout ce que vous envoyez, déplacez ou supprimez peut s’annuler pendant dix secondes. Sioul ne montre ni compteur de non-lus, ni pastilles, ni rouge.

<figure markdown="span">
  [![La page Courriels sur Toutes les adresses : à gauche, Toutes les adresses choisi, puis chaque adresse, l’une dépliée avec ses dossiers (Boîte de réception, Envoyés, Brouillons, Archives, Indésirables, Corbeille) ; en haut, un champ de recherche et Plus de critères… ; au-dessus de la liste, les pastilles Tout, Non lus, Envoyés et Indésirables, le bouton du filtre « Travail ▾ » (aux heures de travail), un carré pour chaque adresse et « Tous les thèmes ▾ » ; puis les courriels par jour, une ligne chacun avec le carré de son adresse, qui, l’objet et l’heure, un petit point devant ceux qui ne sont pas lus, un trombone à côté de ceux qui ont une pièce jointe.](../assets/screens/fr/mail.png){ loading=lazy }](../assets/screens/fr/mail.png "Ouvrir l’image en grand")
  <figcaption>Les dossiers à gauche, les courriels les plus récents au milieu, aucun compteur.</figcaption>
</figure>

## Protégé par défaut {#what-is-protected}

Sans rien régler :

- **Chaque courriel est vérifié à son arrivée.** Vous voyez s’il est *vérifié*, *non vérifié* ou *falsifié* avant de le lire. Les courriels falsifiés, et ceux qui empruntent le nom d’une banque ou d’un service public, attendent à part sur le Porche, avec la raison ([Lire](#reading)).
- **Rien dans un courriel ne s’exécute, et rien ne se charge depuis le réseau sans que vous le demandiez** : personne n’apprend que vous l’avez ouvert, et chaque lien montre où il mène avant de s’ouvrir ([Lire](#reading)).
- **Les pièces jointes passent par l’antivirus de votre système** avant de s’ouvrir, et un programme joint n’est jamais lancé. Sans antivirus, Sioul demande d’abord ; sur Android, qui n’en a pas que Sioul puisse appeler, il dit que le fichier n’est pas vérifié ([Les pièces jointes](#attachments)).
- **Vos courriels voyagent chiffrés.** Sioul n’a aucun réglage pour parler en clair à un serveur de courriel.
- **Rien ne part sans vous**, et vous avez dix secondes pour changer d’avis. Aucun accusé de lecture n’est jamais envoyé. Il n’y a pas de serveur Sioul : vos courriels vont de votre appareil à votre fournisseur, et nulle part ailleurs, sauf si vous choisissez de les envoyer quelque part ([Vie privée et sécurité](privacy-security.md)).

Une fois que vous les avez mis en place :

- **Votre propre filtre à indésirables**, entraîné sur chacun de vos appareils à partir de vos courriels ; vos courriels ne vont à aucun service de filtrage ([Votre filtre à indésirables](#your-own-spam-filter)).
- **Les courriels signés et chiffrés** avec OpenPGP, votre clé dans le trousseau de votre système ou sur une clé de sécurité ([Signer et chiffrer](#signing-and-encrypting)).

## Toutes les adresses {#all-addresses}

- **Une seule liste de tout votre courrier**, du plus récent au plus ancien : ce qui est arrivé à chaque adresse, dans l’ordre où cela a été écrit. Votre propre courrier n’y est pas : ce que vous avez envoyé, ce que vous vous êtes écrit et vos brouillons sont sous **Envoyés** et **Brouillons**, et ne sonnent jamais comme du nouveau courrier, sur aucun appareil. **Toutes les adresses** est en haut de la colonne de gauche, et la page Courriels s’ouvre dessus, sur chaque appareil.
- **Chaque courriel une fois** : un courriel arrivé à deux de vos adresses, ou que vous vous êtes envoyé, fait une seule ligne. Avec plus d’une adresse, le bord gauche de chaque ligne prend la couleur de l’adresse qui la garde, partout où plusieurs adresses se mêlent (ici et dans les résultats d’une recherche) ; vous choisissez la couleur de chaque adresse dans Comptes (**Sa couleur**), et vos autres appareils la dessinent pareil. Une ligne gardée par plusieurs adresses les nomme toutes quand vous la survolez, et un lecteur d’écran dit le nom de l’adresse. Les couleurs restent distinctes pour les formes les plus courantes de daltonisme, jusqu’à six adresses.
- **Une ligne par courriel** dans une fenêtre large, deux sur un petit écran (qui et l’heure, puis l’objet) : qui a écrit (« À Jeanne » pour ce que vous avez envoyé), le bouclier de la vérification de l’expéditeur (survolez-le pour chaque vérification), l’objet, l’heure ; sur un ordinateur, survoler l’objet montre le début du courriel en texte brut, lu dans ce que cet appareil garde, sans rien charger ; les dossiers d’une adresse montrent leurs courriels de la même façon, chaque ligne bordée de la couleur de l’adresse ; un petit point pour ce que vous n’avez pas lu (sur un petit écran, un anneau autour de la photo) ; les jours en en-têtes (« Aujourd’hui », « Hier », « lundi 26 octobre »). Pas d’aperçu, et rien de compté. Sur un petit écran, l’étiquette d’une ligne (« probablement indésirable », un thème) a sa propre ligne sous l’objet, qu’elle ne coupe jamais.
- **Une photo à côté de qui a écrit** : la photo de son contact ; sinon sa photo sur Gravatar, s’il en a mis une ; sinon l’icône du site de son entreprise (pour une adresse chez un fournisseur que des millions partagent, comme Gmail, seulement le courrier du fournisseur lui-même, comme son adresse « no-reply ») : Sioul la demande à l’accueil du site, avec et sans « www. », une fois par semaine pour chaque site, et la demande ne dit rien de votre courrier, ni qui a écrit ni quand ; quand ce site ne donne pas d’icône, le site principal auquel mène son accueil est demandé (`example.email` menant à `email.example.com`, puis à `example.com`) ; sinon, quand l’expéditeur est vérifié, le site vers lequel pointent le plus les liens du courriel lui-même le remplace, un site au nom de l’expéditeur d’abord, jamais un raccourcisseur de liens, un traceur, un réseau social ni le site d’une autre marque, et Sioul retient ce choix pour le domaine de l’expéditeur ; sinon ses initiales sur un disque doux. Les photos sont demandées dès que la liste s’affiche, quelques sites à la fois, et chacune s’affiche dès qu’elle arrive ; une icône trop grande pour une ligne est réduite à la seule image dont une ligne a besoin. La même photo est sur le courriel ouvert, et la page SMS montre les photos de vos contacts. Rien n’est demandé au web pour les indésirables, le courrier usurpé ou hostile, ce qui est dans les Indésirables ou la Corbeille, ni ce que dit un courriel, pour que Sioul n’aille jamais sur le site d’un spammeur ; sur un profil scellé, les photos sont scellées avec lui ; sur un réseau limité, seules les photos de vos contacts, celles déjà gardées et les initiales s’affichent, sauf si vous l’autorisez ([Réglages](#settings)).
- **Des pastilles au-dessus de la liste** : **Tout**, **Non lus**, **Envoyés**, **Indésirables**, une à la fois. **Tout** est ce que vous avez reçu ; ce que vous avez envoyé est sous **Envoyés**, et dans le dossier Envoyés de chaque adresse. Ce que vous avez choisi reste sur cet appareil. Les indésirables attendent sous leur propre pastille, avec leur mot discret (« probablement indésirable », « votre fournisseur : indésirable ») ; ce que vous avez dit ne pas être indésirable reste dans la liste.
- **Ce qui s’affiche, par domaine et par adresse** : à côté des pastilles, un bouton dit ce que montre la liste, « Démarches · Loisirs ». Il ouvre trois cases, **Travail**, **Démarches** et **Loisirs**, cochées selon vos heures : les adresses du travail pendant les heures de travail, celles de vos démarches pendant leurs heures, celles des loisirs le reste du temps, et aucune pendant le sommeil ([Heures](hours.md)). Sur un appareil dont vous avez dit qu’il ne sert qu’à certains domaines, les cases suivent cela aussi, et le **?** dit ce qui attend sur vos autres appareils ([À quoi sert chaque appareil](hours.md#what-each-device-is-for)). Cochez-en une autre, elle s’affiche tout de suite ; vos cases tiennent jusqu’au changement d’heures (un jour au plus), et **Selon vos heures** les remet. Après elles, le carré de chaque adresse l’éteint ou la rallume ; éteinte, seul son contour reste. La liste montre les courriels des adresses allumées dont le domaine est coché (une adresse dont vous n’avez pas dit l’usage compte comme travail : Comptes, « À quoi sert cette adresse »). Sur un petit écran, le filtre est dans la feuille du bouton des dossiers, chaque adresse en toutes lettres. Le **?** du filtre le dit en bref.
- **Le calme** : un courriel dont le moment n’est pas encore venu (vos listes disent plus tard) s’affiche sans son point. Les courriels des expéditeurs bloqués ne s’affichent jamais ; le courrier hostile d’une adresse protégée s’affiche comme « Quelqu’un chez example.org », ses mots cachés.
- **Une adresse éteinte** dans cette liste est dite en tête de la liste, avec **La rallumer** : elle n’est cachée qu’ici, ses courriels restant dans sa boîte de réception. Ce que montrent les domaines, le bouton du filtre le dit.
- **Tout ce que l’appareil garde**, les plus récents d’abord : faites défiler jusqu’à ce que vous ayez fini, les courriels plus anciens arrivent à mesure. Rien au bout de la liste ne dit qu’il en reste ; jusqu’où les courriels sont gardés est un réglage de chaque adresse (Comptes). La recherche au-dessus cherche dans toutes les adresses ; **Plus de critères…** ouvre la recherche par conditions.
- **Un clic ouvre un courriel** à côté de la liste ; Retour le ferme, la liste là où elle était. Ctrl et Maj en choisissent plusieurs, d’une adresse à l’autre, pour les marquer comme lus, les archiver, les supprimer ou les déplacer d’un coup, ou les glisser sur un dossier. Un clic droit propose ce que propose la ligne d’un dossier. Un courriel arrivé sur deux de vos adresses ne fait qu’une ligne : le marquer comme lu ou le supprimer le fait sur les deux.
- **Chaque adresse a sa lettre** sur sa couleur, jamais deux fois la même, pour que deux adresses qui commencent pareil se lisent quand même.
- **Sur un petit écran**, un appui ouvre un courriel par-dessus la liste, et Retour ramène la liste là où elle était. Un appui long sur une ligne ouvre son menu ; **Sélectionner** y commence une sélection, un appui ajoute ensuite le suivant. Le titre en haut de la liste est un menu de ce que la liste peut montrer, comme la colonne de gauche sur un ordinateur : **Toutes les adresses**, **Brouillons**, la boîte de réception de chaque adresse, puis **Tous les dossiers…** ; la flèche de retour devant lui ouvre vos adresses, leurs dossiers et le filtre. Quand la liste s’affiche, Sioul ramène aussitôt les autres dossiers (une fois par minute au plus), comme le ferait **Tout actualiser**, au pied de la colonne de gauche, pour que ce que vous avez envoyé depuis votre ordinateur y soit aussi.
- La notification de nouveaux courriels en nomme jusqu’à trois, chacun avec son bouton là où le système montre des boutons, et un clic ou un appui sur elle ouvre le premier ([Les nouveaux courriels, dits à leurs heures](porch.md#new-mail-told-at-its-times)) ; celle qui n’en nomme aucun ouvre cette liste en haut.

## Les dossiers {#folders}

- **À gauche**, chaque adresse avec ses dossiers principaux : Boîte de réception, Envoyés, Brouillons, Archives, Indésirables, Corbeille. Les autres sont repliés sous **Autres dossiers**. Le dossier que vous avez choisi pour les usurpations s’appelle **Usurpations**, quel que soit son nom sur le serveur ([Le Porche](porch.md#forged-mail)), et votre filtre à indésirables n’en apprend jamais rien.
- **Un petit point** marque un dossier qui a du nouveau. Combien, c’est dit en toutes lettres quand vous l’ouvrez.
- **Un dossier montre tout ce que l’appareil garde**, les plus récents d’abord ; les plus anciens arrivent à mesure que vous faites défiler.
- **Chercher**, en haut d’un dossier : par expéditeur, destinataire et objet. **Plus de critères…**, à côté, cherche partout, par conditions ([plus bas](#searching)).
- **Par conversation**, dans le menu du titre de la liste : un courriel et ses réponses ensemble, sous le plus récent, avec leur nombre ; vos propres réponses viennent des Envoyés, de toutes vos adresses. Chaque liste garde son propre choix sur cet appareil : toutes les adresses, un dossier, les résultats d’une recherche. Les courriels sont liés par leurs propres références, jamais par le seul objet.
- **Non remis** : un courriel que vous avez envoyé et qu’un avis de non-remise dit n’être jamais parvenu à quelqu’un porte ces mots, dans chaque liste et sur le courriel lui-même ; ils ouvrent l’avis, qui dit à qui et pourquoi. Chaque sorte d’avis compte : l’avis standard, celui de Gmail, le « Undeliverable » d’Exchange, et l’avis propre d’un serveur en français, en anglais, en allemand, en espagnol ou en italien. Un avis qui dit seulement que la remise est retardée laisse le courriel sans marque, puisqu’il peut encore arriver. C’est le préréglage **Un courriel non arrivé, dit** qui agit ([Règles](rules.md#presets)) : désactivé, rien n’est marqué.
- **Rapide à ouvrir** : chaque dossier garde un petit index de ce que disent ses courriels (qui, à qui, l’objet, la date), lu dans chaque courriel une fois pour toutes, et gardé sur cet appareil seul, lisible par vous seul. La liste d’un dossier lit cet index, jamais de nouveau chaque courriel ; seul le courriel que vous ouvrez est lu en entier.

Un clic droit sur un dossier (un appui long sur un écran tactile) propose **En garder une copie ici**, coché quand une copie est gardée (le décocher demande d’abord, avec **Ne plus en garder de copie** ; le serveur garde tous les courriels dans les deux cas ; la boîte de réception est toujours gardée), et **Supprimer ce dossier vide**, pour un dossier vide à vous. **Nouveau dossier**, le petit dossier à côté du nom d’une adresse dépliée, en crée un sur son serveur.

## Lire {#reading}

Un courriel s’ouvre à droite ; les dossiers se replient pendant que vous lisez.

<figure markdown="span">
  [![Un courriel ouvert à côté de la liste : au-dessus, Répondre, Transférer, Ajouter, Lier à…, Archiver, Supprimer, Indésirable et ⋮ ; puis son expéditeur, son adresse marquée « vérifié », à qui et quand, l’objet ; puis son texte, la signature estompée, et en bas « Affiché sans risque : rien de distant ne se charge, rien ne s’exécute. »](../assets/screens/fr/mail-reader.png){ loading=lazy }](../assets/screens/fr/mail-reader.png "Ouvrir l’image en grand")
  <figcaption>Un courriel : qui l’a envoyé et jusqu’où c’est vérifié, puis son texte, rendu sûr.</figcaption>
</figure>

**En haut, son objet, puis qui a écrit à qui.** L’objet est la ligne la plus grande, celle que l’œil trouve d’abord, comme le titre d’une fiche. Dessous, sur un ordinateur qui a la place, deux lignes : qui a écrit, avec le bouclier, et quand, à droite ; puis son adresse, et à qui, à droite, la première personne et **+N** pour les autres, qui les ouvre toutes. Une fenêtre étroite et un téléphone gardent une ligne chacun pour À, Cc et la date. Un nom qui ne fait que répéter son adresse ne s’affiche qu’une fois. Chaque nom et chaque adresse se sélectionnent et se copient ; un clic droit sur l’un d’eux (un appui long sur un écran tactile) propose de copier le nom, l’adresse, ou les deux sous la forme `Name <address>`.

**D’abord, qui l’a envoyé, et jusqu’où c’est prouvé.** Sioul vérifie lui-même chaque courriel à son arrivée, en demandant au domaine de l’expéditeur si le courriel est bien le sien :

- **vérifié** : le domaine s’en porte garant ;
- **non vérifié** : rien ne prouve ni l’un ni l’autre, et la raison est dite ;
- **falsifié** : le domaine dit qu’il ne l’a pas envoyé, et demande qu’un tel courriel soit tenu à part. Les courriels falsifiés sont mis de côté sur le Porche, avec la raison, et jamais supprimés.

Un courriel qui emprunte le nom d’une banque, d’un service public ou de votre propre domaine, même écrit avec des lettres qui se ressemblent, est mis de côté lui aussi. Le bouclier à côté de l’expéditeur le dit seul, sans mot à côté de l’adresse : le survoler montre son mot et chaque vérification, et un lecteur d’écran les lit ([comment un expéditeur est vérifié](#how-a-sender-is-checked)).

**Puis son texte, affiché sans risque.** Les courriels HTML gardent leurs paragraphes, leurs listes, leur texte en gras, leurs liens et leurs images, et rien d’autre : pas de styles, pas de scripts. Les images que le courriel porte s’affichent tout de suite. Celles qu’il irait chercher sur le réseau attendent : une ligne discrète au-dessus du texte dit « Ce courriel a 3 images du réseau. », avec **Les charger**, pour cette fois, et, quand l’expéditeur est vérifié, **Toujours pour cet expéditeur**. Rien ne s’exécute, et rien ne se charge sans que vous le demandiez : aucun expéditeur n’apprend que vous avez ouvert le courriel ; les images qu’un courriel marque comme minuscules ou cachées, qui ne servent qu’à signaler l’ouverture, sont laissées de côté quel que soit votre choix, et toute autre n’est chargée que si vous le demandez, ou comme votre réglage le dit. Il se lit avec l’espacement de Sioul, les lignes un peu plus serrées que dans une note que vous modifiez : les hauteurs de ligne de l’expéditeur, ses lignes vides et ses blocs d’espacement sont laissés de côté, jamais un mot, si bien que l’avis d’une banque et le message d’un ami se ressemblent et que le texte commence en haut. Les courriels précédents qu’une réponse cite sont repliés sous **Afficher les courriels précédents** ; une signature est estompée.

**Chaque lien dit où il mène avant de s’ouvrir** : son site en gras et son adresse complète, sous le courriel, tant que le pointeur est dessus. Sur un écran tactile, le premier toucher montre l’adresse et le second l’ouvre. Seuls les liens web et de courriel s’ouvrent ; un lien de courriel ouvre un nouveau courriel dans Sioul, vers cette seule adresse.

Au-dessus du courriel, chacune avec son mot (sur un ordinateur, une ligne trop étroite pour toutes passe sur une deuxième ; sur un téléphone, celles qui n’y ont pas de place attendent dans son **⋮**, avec leurs mots, Répondre, Archiver et Supprimer restant sur la ligne) :

- **Répondre**, **Répondre à tous** (seulement quand il y a d’autres personnes à qui répondre), **Transférer** ;
- **Ajouter ▾** (tout ce que vous faites dans Sioul, fait à partir du courriel : une tâche, un événement, une note, l’expéditeur dans vos contacts ou comme client, la pièce jointe comme papier, un contrat, un paiement d’après ce qu’il dit, une facture… ; **Répondre** répond : [Faire quelque chose de nouveau à partir d’une chose](ties.md#add)) et **Lier à…** (tout ce que Sioul garde, de chaque type : une tâche, une note, un projet, un papier, un courrier, un paiement…) ;
- **Archiver** (absent des archives elles-mêmes), **Supprimer**, **Indésirable** (sur un courriel que rien n’a signalé : celui qu’il reste à trancher a **Indésirable** et **Pas indésirable** dessous à la place, [plus bas](#your-own-spam-filter)) ;
- **Se désabonner**, sur une infolettre ou le courriel d’une liste qui dit comment la quitter ([plus bas](#unsubscribing)).

Archiver, supprimer et mettre aux indésirables se font tout de suite, avec **Annuler** dans la ligne d’état pendant dix secondes ; le serveur n’est prévenu qu’après. Il n’y a pas de « Voulez-vous vraiment ? ». Dans la corbeille, **Supprimer définitivement** supprime pour de bon, avec les mêmes dix secondes.

Un courriel que vous archivez, mettez aux indésirables, à la corbeille ou déplacez **reste sur cet appareil** : sa copie passe aussitôt dans l’autre dossier, là où le serveur l’a mis, si bien qu’un lien, une tâche ou la carte de l’écran d’accueil sur Android l’ouvre toujours, et qu’un courriel ouvert d’ailleurs reste ouvert. Quand un serveur ne dit pas où il l’a mis, sa copie arrive à la prochaine synchronisation de ce dossier, en quelques minutes ; d’ici là, ouvert d’ailleurs, il dit « En route vers Archives · travail@example.org. Il s’ouvre dès que sa copie est ici. » et s’ouvre quand elle arrive.

Ce que vous marquez **Indésirable** ou **Pas indésirable** apprend à votre propre filtre à son prochain apprentissage ([plus bas](#your-own-spam-filter)).

**Indésirable** et **Pas indésirable** tranchent pour un courriel que votre filtre a signalé (probablement indésirable, peut-être indésirable, probablement pas indésirable), un que votre fournisseur dit indésirable, et tout courriel du dossier des indésirables : à côté de son mot discret sur un ordinateur, dans son menu (un appui long sur un écran tactile), et dans le lecteur. **Indésirable** le met dans le dossier des indésirables, ou l’y laisse ; **Pas indésirable** l’en sort, ou le laisse où il est sans sa marque. Sa ligne change aussitôt, avec **Annuler** pendant dix secondes, et ce que vous avez dit apprend à votre filtre, comme sur le Porche.

Le ⋮ au bout de cette rangée agit sur le courriel lui-même : marquer comme lu ou non lu, suivre, **Déplacer vers…**, **Pour les prochains courriels comme celui-ci…** (plus bas), **Ouvrir le contact** (quand l’expéditeur est l’un de vos contacts), **Comment cette personne vous joint…** (sa liste, où vous pouvez aussi la bloquer, Passent toujours, ce qui vous joint de sa part : [La fiche d’une personne](notifications.md#a-persons-sheet)) et **Voir la source**. Dans la liste, un clic droit sur un courriel (un appui long sur un écran tactile, ou la touche Menu) propose **Sélectionner**, Répondre, Transférer, **Copier l’adresse de l’expéditeur**, les marques, **Thème…**, Archiver, Supprimer, Indésirable (ou, sur un courriel à trancher, Indésirable et Pas indésirable), **Déplacer vers…**, **Pour les prochains courriels comme celui-ci…**, puis **Ajouter ▸** et **Lier à…**. Le menu du Porche sur un courriel propose **Marquer comme lu**, **Écarter**, **Pour les prochains courriels comme celui-ci…**, **Ajouter ▸** et **Lier à…**.

**Chaque chose à un seul endroit.** Tout ce qui fait quelque chose de nouveau à partir d’un courriel est dans **Ajouter ▾**, et seulement là : un contrat (**Ajouter ▾ ▸ Un contrat**, l’expéditeur pour partie), un paiement dans vos budgets (**Ajouter ▾ ▸ Un paiement, d’après ce que dit le message**, son formulaire rempli d’après le courriel : [Les courriels qui parlent d’argent](budgets.md#mail-about-money)), l’expéditeur comme contact (**Ajouter ▾ ▸ L’expéditeur, dans vos contacts**, quand il n’est dans aucun de vos carnets d’adresses), une tâche, une note… Ce qui agit sur le courriel lui-même est dans **⋮** (ou dans la rangée au-dessus). Ce qui agit sur les courriels encore à venir est une seule entrée de **⋮** : **Pour les prochains courriels comme celui-ci…** ouvre la fiche d’une règle, son « quand » rempli d’après ce courriel (le domaine ou l’adresse de son expéditeur, ce que Sioul y reconnaît, son projet), où vous choisissez ce que Sioul fait de tels courriels quand ils arrivent : les rattacher à un projet, leur donner un thème, garder leurs pièces jointes dans Papiers, faire une tâche de chacun, vous prévenir ([Règles](rules.md#from-a-message)). Elle n’est pas proposée pour les courriels que le Porche retient, que les règles ne voient jamais : acceptez d’abord l’expéditeur.

Ouvrir un courriel le marque comme lu, comme le fait tout logiciel de courriel. Sur un appareil dont vous avez dit qu’il n’est pas fait pour son adresse, il n’est marqué comme lu que sur cet appareil, comme le dit une ligne au-dessus de son texte : il reste nouveau sur l’appareil fait pour elle, et **Marquer comme lu** le marque lu partout ([À quoi sert chaque appareil](hours.md#what-each-device-is-for)). Sioul n’envoie jamais d’accusé de lecture.

**Un courriel ouvert d’ailleurs** (un courriel que nomme la notification de nouveaux courriels, ce à quoi une tâche, un événement, une note ou un projet est lié, la source d’une tâche, un lien vers un courriel écrit dans une note, le courriel d’où vient une ligne d’argent dans Budgets, **Ouvrir le courriel** sur la notification d’un code ou sur sa carte du Porche, **Son invitation** sur la carte d’un événement) s’ouvre dans le lecteur du Courrier, la première fois aussi, à côté de la liste que montre le Courrier (Toutes les adresses, quand le Courrier n’était pas encore ouvert) : jamais un dossier à sa place. Sur Android, un courriel ou un code de la carte de l’écran d’accueil s’ouvre sur le Porche, dans son lecteur, quand le Porche le montre, et sinon dans le lecteur du Courrier. Le lecteur dit « Ouverture du courriel… » aussitôt, pendant que Sioul le cherche sur cet appareil ; quand il n’est pas dans une boîte de réception, son en-tête dit où (« Dans Archives · travail@example.org »). Sans copie ici, Sioul demande à vos serveurs, en lecture seule, comme le fait une recherche (« Recherche sur vos serveurs… »), apporte la copie ici, non lue comme elle l’était, et l’ouvre ; quand aucun ne l’a : « Ce courriel n’est plus dans votre courrier. Il a été supprimé, ici ou sur un autre appareil. » ; quand un serveur ne répond pas : « Sioul ne peut pas joindre votre serveur de courriels pour l’instant. Il cherche de nouveau dès qu’il le peut. » **Retour** (ou Échap) revient à la page d’où vous l’avez ouvert, avec la carte où vous étiez ; un courriel ouvert ensuite depuis la liste du Courrier est au Courrier, et Retour y reste. Un lien vers un courriel est le même quelle que soit son écriture (`mid:<…>`, nu ou encodé), et ouvre la copie qui passe en premier : la boîte de réception avant vos propres dossiers, les archives, les envoyés, les indésirables, la corbeille et « Tous les messages » de Gmail. Un courriel que Sioul a déplacé et dont la copie n’est pas encore arrivée dit vers où il est en route, et s’ouvre quand elle arrive ([plus haut](#reading)). Un courriel qui n’est pas sur cet appareil pour l’instant le dit à la place du lecteur : « Ce courriel n’est pas sur cet appareil pour l’instant. Il a peut-être été déplacé. » Un courriel sans Message-ID (rare, surtout des indésirables) peut lui aussi être lié : Sioul le nomme par une empreinte de son expéditeur, de ses destinataires, de sa date et de son objet, la même sur chaque appareil. 

### Plusieurs à la fois {#several-at-once}

- ++ctrl++ + clic ajoute un courriel à la sélection ou l’en retire ; ++"Maj"++ + clic prend tout depuis le dernier cliqué ; ++ctrl+a++ prend tout ; ++"Échap"++, rien. Sur un écran tactile, un appui long ouvre le menu d’un courriel : **Sélectionner**, puis un toucher en choisit d’autres, ou en retire un.
- Une barre les marque alors comme lus, les archive, les supprime ou les déplace, sous un seul **Annuler**, quel que soit leur nombre.
- **Glissez-les** sur n’importe quel dossier de n’importe quelle adresse, avec une souris ou un pavé tactile : le dossier sous le pointeur est entouré. Depuis les résultats d’une recherche aussi, et c’est ainsi qu’on trie une boîte chargée : les dossiers reviennent à la place de la recherche le temps du glisser. Vers une autre adresse, un courriel n’est retiré de la première qu’une fois que le second serveur l’a reçu.
- **Déplacer vers…**, dans la barre ou dans le menu d’un courriel (clic droit, ⋮, ou la touche Menu), fait de même au clavier, et sur un écran tactile.

<figure markdown="span">
  [![Les résultats d’une recherche, tous choisis, tenus au-dessus des dossiers : les dossiers sont revenus à gauche à la place de la recherche, Archives entouré sous l’étiquette « 7 courriels » ; au-dessus de la liste, « 7 sélectionnés » avec Marquer comme lu, Archiver, Supprimer, Déplacer vers… et ×.](../assets/screens/fr/mail-search-drag.png){ loading=lazy }](../assets/screens/fr/mail-search-drag.png "Ouvrir l’image en grand")
  <figcaption>Trier depuis une recherche : les courriels choisis, glissés sur un dossier.</figcaption>
</figure>

### Les thèmes {#topics}

Un thème est un mot discret sur un courriel, comme Santé, Impôts ou Chorale : une façon de regarder votre courrier, jamais un dossier. Rien ne bouge, et rien ne vous demande de ranger quoi que ce soit.

- Dans la lecture, le petit bouton en forme d’étiquette au bout de la ligne du thème (**Choisir un thème** quand il n’en a pas), et **Thème…** dans le menu d’un courriel ou dans la barre au-dessus d’une sélection, donnent un thème à un courriel ou à plusieurs à la fois, le changent ou le retirent, dans **Toutes les adresses** comme dans les dossiers de chaque adresse. Choisissez-en plusieurs avec Ctrl et Maj, ou sur un écran tactile avec **Sélectionner** dans le menu d’une ligne (un appui long), puis un appui sur chacun. Le thème qu’ils ont en commun est coché ; un clic sur le thème coché le retire. **Nouveau thème…** le crée et le donne d’un seul geste. Les thèmes eux-mêmes se renomment et se retirent dans le ⚙ de la page, sous **Thèmes** ([Réglages](#settings)).
- **Toujours <thème> pour cet expéditeur**, ou **Jamais…**, dans le même menu : le courrier de l’expéditeur le prend, ou ne le prend jamais. Une réponse prend le thème que vous avez donné à sa conversation.
- **Le filtre par thème**, à côté du filtre par usage, montre le courrier d’un seul thème. Le thème s’affiche discrètement après l’objet, dans **Toutes les adresses** comme dans chaque dossier, et dans la lecture avec ce qui le lui donne.
- Chaque geste dit ce qu’il a fait, avec **Annuler**. Dans le ⚙ de la page Courriels, **Thèmes** les liste, les renomme et les retire, et sur un ordinateur ou une tablette **Groupes remarqués par Sioul** rassemble par leurs mots, quand vous appuyez sur **Chercher des groupes**, les courriels qu’aucun thème ne nomme encore : **Le nommer** donne un thème à tout le groupe, une fois mille courriels gardés ici, nommé quand un thème proposé ou un type de site en tient la plupart, et, une fois deux cents courriels gardés ici, **Toujours un thème…** range tout le courrier d’un expéditeur qui vous écrit beaucoup, et qu’aucun thème ne nomme encore, sous le thème que vous nommez (trois tels expéditeurs au plus, ici seulement, jamais sur le Porche).

**Pour commencer**, Sioul connaît quelques thèmes (Banque, Impôts, Santé, Téléphone et internet…) par leurs expéditeurs, ceux qu’il peut prouver : une fois assez de courrier ici, ceux qui trouvent cinq courriels ou plus commencent d’eux-mêmes, dit une fois sur le Porche ; les autres attendent dans **Thèmes**, un toucher chacun. Commencé, un thème est le vôtre : il se renomme ou se retire comme les autres. Deux d’entre eux lisent aussi l’objet d’un courriel que rien d’autre ne nomme, son expéditeur vérifié : **Connexion et sécurité** (codes, mots de passe à réinitialiser, nouvelles connexions) et **Commandes et livraisons** (commandes, colis, reçus). Un thème à vous nommé de même, comme « Identifiants et mots de passe », prend les mots de Connexion et sécurité tels quels, son nom gardé.

Les thèmes et les projets sont indépendants : un projet est une chose à mener à bien, un thème une part durable de la vie.

**Icônes et couleurs.** Un thème peut montrer une icône avant son nom, et une couleur si vous en voulez une : dans le ⚙ de la page Courriel, **Thèmes**, **Icône et couleur…** à côté de chacun. Cherchez une icône par un mot (banque, colis, facture…) et choisissez-la, ou **Pas d’icône** ; la couleur reste éteinte tant que vous ne l’allumez pas, puis la palette vient d’abord, toute autre couleur ensuite. L’icône se montre partout où le thème se montre : les lignes du courrier, le lecteur, le filtre par thème. Un thème que Sioul a commencé à partir de ce qu’il connaît (Banque, Commandes et livraisons…) vient avec une icône que vous pouvez changer ou retirer. Chaque appareil montre la même chose.

### Se désabonner {#unsubscribing}

Une infolettre ou le courriel d’une liste qui dit comment la quitter a **Se désabonner** au-dessus. Un clic, et dix secondes plus tard Sioul fait ce que la liste demande :

- il **prévient le serveur de la liste**, quand elle le propose et que sa signature prouve que la demande vient bien d’elle : le « en un clic » que proposent la plupart des infolettres ;
- sinon il **envoie à la liste le courriel qu’elle demande**, depuis l’adresse où l’infolettre est arrivée ; le courriel va dans Envoyés comme les autres ;
- sinon, quand seule une page web peut le faire, il **ouvre cette page** dans votre navigateur, tout de suite : vous terminez là-bas.

**Annuler** reste dans la ligne d’état pendant ces dix secondes. Ensuite la ligne dit « Désabonnement de Lettres & Pixels fait. », ou pourquoi pas. Le courriel lui-même reste où il est.

Se désabonner suit la preuve, pas le verdict. D’un expéditeur que Sioul a vérifié (son domaine a signé le courriel), **Se désabonner** fonctionne quel que soit le verdict, le vôtre ou celui d’un filtre, et dans le dossier des indésirables aussi, le courriel y restant : certains indésirables passent par de vrais services d’envoi parce que quelqu’un leur a donné votre adresse sans vous demander, et ces services vous laissent partir. Le bouton reste en retrait, estompé, sur un courriel falsifié, qui emprunte un nom, hostile ou d’un expéditeur que vous avez bloqué ; sur un indésirable, un doute de votre filtre ou un courriel du dossier des indésirables d’un expéditeur que rien ne vérifie ; et quand rien ne prouve que l’adresse qu’il donne appartient à la liste : y répondre dirait à son expéditeur que votre adresse est lue, ou toucherait quelqu’un d’autre. Son info-bulle, ou un toucher sur un écran tactile, dit pourquoi. Sur un courriel dont votre filtre doute seulement, **Pas indésirable** ramène le bouton.

Une liste quittée montre **Abonnement arrêté**, et depuis quand. Si ses courriels continuent d’arriver, bloquez l’expéditeur : ⋮ ▸ **Comment cette personne vous joint…** ▸ **Bloqué**. Les listes quittées sont dans le ⚙ de la page Courriels, sous **Listes quittées**, sur cet appareil.

**Quitter les listes des courriels que vous dites indésirables.** Quand vous dites **Indésirable** sur un courriel dont la liste propose le désabonnement en un clic, Sioul quitte aussi cette liste, avec les mêmes dix secondes et **Annuler** ; dire **Pas indésirable** pendant ces dix secondes l’annule. Pour arrêter cela, décochez « Quand vous dites Indésirable, quitter aussi sa liste si elle propose le désabonnement en un clic » dans le ⚙ de la page Courriels. Pour les courriels que vous avez dits indésirables auparavant, le même ⚙ a une ligne sous **Listes quittées**, « Quitter les listes des courriels que vous dites indésirables », quand il y en a : elle les nomme, et **Quitter ces 2 listes** (ou **Quitter cette liste**) les fait l’une après l’autre, avec **Annuler** pendant dix secondes, puis une ligne pour la fin (« 2 listes quittées ; 1 n’a pas répondu. »). Une liste qui n’a pas répondu y reste pour un autre essai.

Sioul ne prévient un serveur que pour un expéditeur prouvé : un courriel que vous avez dit indésirable vous-même (le dossier des indésirables ou le verdict d’un filtre n’est pas votre parole), un expéditeur vérifié, le désabonnement en un clic et aucune autre façon, une liste que vous n’avez pas déjà quittée et à laquelle vous n’avez pas dit **Pas indésirable**. Une demande à quelqu’un d’autre dirait seulement à celui qui a falsifié le courriel que votre adresse est lue. Sur un ordinateur, `sioul mail leave-spam` les liste sans contacter personne ; `sioul mail leave-spam --go` les quitte.

### Les invitations {#invitations}

Un courriel qui apporte une invitation la montre au-dessus du texte : **Accepter**, **Peut-être**, **Décliner**. L’événement va dans votre agenda et votre réponse part vers la personne qui organise. Un événement publié a **Ajouter à mon agenda** ; un événement annulé, **Le retirer de mon agenda**. Son heure est dite à l’horloge de votre appareil ; une invitation écrite sur une autre horloge dit les deux, comme la carte d’un événement (« 10:00 – 10:30 ici · 04:00 – 04:30 New York »). Votre réponse part avec le nom et l’adresse de votre compte, ou l’adresse seule quand le compte n’a pas de nom.

Une invitation que son organisateur a changée ou annulée depuis le dit, et n’offre rien à répondre : ouvrez son message le plus récent pour répondre à la réunion telle qu’elle est. La réponse d’un invité à une réunion que vous organisez dit qui a répondu et quoi, et si la réunion est encore dans votre agenda.

### Les pièces jointes {#attachments}

Les pièces jointes sont repliées sous le courriel, une ligne chacune, avec leur type, leur nom et leur taille, et ses boutons **Ouvrir**, **Enregistrer** et **Garder dans les papiers**.

- **L’antivirus de votre système vérifie chacune avant qu’elle s’ouvre ou soit enregistrée** : sous Windows, celui de Windows (Microsoft Defender, ou celui que vous avez installé), nommé au-dessus des pièces jointes quand Windows le nomme ; ClamAV sous Linux et macOS quand il est installé. S’il trouve une menace, rien ne s’ouvre et la copie est effacée.
- **Un programme, un script, un raccourci ou un installateur n’est jamais lancé depuis un courriel**, vérifié ou non : enregistrez-le si vous lui faites confiance, et lancez-le vous-même.
- **Sans antivirus, ou quand il ne répond pas**, Sioul ne refuse pas : il dit que le fichier n’a pas été vérifié et peut être dangereux, demande une fois avant de l’ouvrir ou de l’enregistrer (**L’ouvrir sans vérification**, **L’enregistrer sans vérification**), et dit comment en avoir un ou l’activer. Annuler, et rien ne s’ouvre.
- **Un fichier plus gros que ce que l’antivirus examine** n’est jamais dit sain : Sioul dit qu’il n’a pas été examiné parce qu’il est trop gros, et demande de la même façon.
- **Sur Android**, qui n’a pas d’antivirus que Sioul puisse appeler, les pièces jointes ne sont pas vérifiées, et Sioul le dit dans le courriel et après chaque ouverture, plutôt que de demander chaque fois. Une pièce jointe s’ouvre dans l’application que vous choisissez (Android demande laquelle quand aucune n’est réglée pour ce type de fichier), qui peut lire ce seul fichier et rien d’autre de Sioul ; les installateurs d’Android (`.apk`) ne s’ouvrent jamais, comme les programmes. **Enregistrer…** demande à Android où mettre le fichier.
- **Sous Windows et macOS, les fichiers que vous ouvrez ou enregistrez portent la marque du système qui dit qu’ils viennent d’Internet**, pour que le système les traite avec son soin habituel : Office les ouvre en mode protégé, macOS les vérifie avant qu’ils se lancent.
- **Les pièces jointes des courriels mis de côté ne s’ouvrent pas.**
- **Garder dans les papiers** en range une dans vos [papiers](papers.md) : vérifiée, puis gardée (sur Android, gardée sans vérification), et vous dites ce que c’est.

## Écrire {#writing}

**Écrire** est toujours au même endroit. Vous écrivez en Markdown, et les retours à la ligne sont gardés comme vous les tapez, comme dans une messagerie instantanée : une ligne vide commence un paragraphe. **Aperçu** montre le courriel tel qu’il apparaîtra.

- **Cc, Cci** sont repliés jusqu’à ce que vous en ayez besoin. Quand vous avez plusieurs adresses, **De** choisit celle qui envoie ; une réponse part de l’adresse à laquelle elle répond.
- **Joindre**, ou déposer des fichiers sur la fenêtre. **Un papier**, à côté, joint l’un de vos [papiers](papers.md) ; un papier qui a expiré, ou plus vieux que ce qui est demandé d’habitude, le dit dans la liste.
- **Votre signature** est placée sous le texte quand le brouillon commence, après la ligne habituelle « -- », pour que vous voyiez ce qui part. Votre nom et votre signature se règlent par adresse dans Comptes (**Nom et signature…**).
- **En répondant**, la fenêtre dit « Sous votre texte : le courriel de Camille du …, cité ». La citation est ajoutée quand le courriel part.
- **Les brouillons s’enregistrent pendant que vous tapez.** Fermer la fenêtre ne perd rien : le brouillon attend dans Brouillons, à gauche. Ils rejoignent vos autres appareils scellés quand vous [partagez entre eux](sharing.md), et une copie de chacun va dans le dossier Brouillons de votre serveur en quelques minutes, pour que vos autres logiciels de courriel voient ce que vous écrivez. Un brouillon que vous envoyez ou supprimez dans Sioul quitte aussi le serveur ; un brouillon envoyé ou supprimé dans un autre logiciel n’y est pas remis, et reste dans Sioul jusqu’à ce que vous le changiez ou le supprimiez ici. Un brouillon que vous chiffrez, ou qui répond à un courriel chiffré ou le transfère même quand Chiffrer est décoché, y va chiffré pour votre propre clé, son objet et ses Cci aussi, ou pas du tout quand votre clé n’est pas sur cet appareil : rien d’une conversation chiffrée n’est lisible sur le serveur. Quand le serveur refuse de garder un brouillon (une boîte pleine), la fiche de l’adresse dans Comptes le dit une fois, et Sioul réessaie plus tard ; votre brouillon reste dans Sioul. Ce qu’il répond ou transfère s’ajoute à l’envoi, pas à la copie ; les pièces jointes au-delà de 25 Mo en tout n’y vont pas.

**Envoyer** (ou ++ctrl+"Entrée"++) attend dix secondes, avec **Annuler**, avant que le courriel parte. Puis une copie va dans Envoyés. Rien n’est jamais envoyé sans vous.

Le courriel part en HTML pour qui lit le HTML, et en texte brut, le Markdown lui-même, pour les autres.

### Depuis d’autres applications {#from-other-apps}

- **Sur Android**, Sioul est dans le menu de partage du système : partagez une photo, un PDF, un lien ou un texte vers **Sioul**, et un nouveau courriel s’ouvre avec, depuis votre adresse habituelle. Vos adresses y sont aussi, chacune à part (Android 10 et plus récent) : choisissez-en une, et le courriel part d’elle. Un appui long sur l’icône de Sioul les montre aussi, **Écrire depuis …**.
- **Les fichiers** sont copiés dans Sioul à leur arrivée. La fenêtre dit « Ajout des 2 fichiers… » jusqu’à ce qu’ils soient là, et **Envoyer** les attend. Les copies s’en vont une fois le courriel envoyé ou supprimé.
- **Les liens de courriel** (`mailto:`), dans un navigateur ou une autre application, ouvrent un nouveau courriel dans Sioul, avec son adresse, son objet et son texte, quand Sioul est votre application de courriel. Sur Android, le système demande la première fois quelle application les ouvre. Sous Linux, choisissez Sioul comme logiciel de courriel : KDE, **Configuration du système ▸ Applications par défaut** ; GNOME, **Paramètres ▸ Applications ▸ Applications par défaut** ; sur tout bureau, dans un terminal, `xdg-mime default com.aurelienpierre.Sioul.desktop x-scheme-handler/mailto`. Un lien cliqué pendant que Sioul est ouvert s’ouvre dedans. Pas encore sous Windows ni macOS.
- **Rien n’est envoyé** avant que vous appuyiez sur **Envoyer**. Les autres applications ne voient rien de vos comptes, sinon les adresses du menu de partage.

### Signer et chiffrer {#signing-and-encrypting}

Le chiffrement n’est pas là pour le principe : c’est ce qui permet aux courriers que les organismes gardent aujourd’hui derrière leurs portails de revenir dans vos courriels, lisibles par vous seul ([pourquoi](privacy-security.md#why-sioul-encrypts-mail)).

Quand vous avez une clé OpenPGP (créée ou importée dans [Comptes ▸ Chiffrement](accounts.md#encryption)), la fenêtre d’écriture a deux petits interrupteurs, **Signer** et **Chiffrer**.

- **Signer** permet aux personnes à qui vous écrivez de vérifier que le courriel est de vous et qu’il n’a pas été changé en chemin.
- **Chiffrer** rend le courriel lisible seulement par elles et par vous. Cela fonctionne quand Sioul connaît la clé de chaque destinataire ; sinon il dit pour qui la clé manque, et **Chercher leurs clés** les demande. Sioul ne cherche que quand vous appuyez, puisque chercher dit à un serveur à qui vous écrivez.
- **L’objet n’est pas chiffré** : quiconque transporte le courriel peut le lire. Gardez-le neutre.
- **Cci reste caché** : chiffré, chaque destinataire en Cci reçoit sa propre copie, chiffrée pour lui et pour vous, si bien que personne d’autre ne peut savoir qu’une clé a été ajoutée pour lui. Votre clé de sécurité n’est sollicitée qu’une fois pour toutes les copies.
- Vos courriels portent votre clé publique, pour que les personnes qui vous répondent puissent chiffrer.
- **Répondre à un courriel chiffré** le garde chiffré : Sioul coche **Chiffrer** quand il le peut, et n’ouvre le courriel auquel vous répondez qu’au moment où vous appuyez sur **Envoyer**, avec le même code PIN que la signature. Sans chiffrement, votre réponse part sans la citation, et un transfert ne part pas. Ce que vous tapez dans votre réponse est gardé comme tout brouillon : en clair sur chacun de vos appareils, et scellé entre eux.

Un courriel chiffré est déchiffré quand vous l’ouvrez ; une signature est vérifiée et dite sous l’expéditeur : « Chiffré · Signé par … » ; « Signé avec une clé révoquée » ou « Signé avec une clé qui n’était pas valide à cette date » quand la clé ne tenait plus ou avait expiré ; « La signature ne correspond pas au texte » quand le texte a été changé. Le tout en couleurs chaudes, jamais en rouge.

Votre clé peut vivre sur une clé de sécurité, comme une YubiKey, qui ne la donne jamais, sur un ordinateur comme sur un téléphone ou une tablette ([plus bas](#your-key-on-a-security-key)).

## Pendant le calme {#in-quiet-time}

En dehors des heures de travail, les adresses du travail se replient dans la colonne, sans leurs points ; de même toute adresse dont les heures n’apportent pas le domaine maintenant, ou à laquelle cet appareil ne sert pas, et toutes les adresses pendant le sommeil. **Toutes les adresses** coche ce que les heures apportent : les adresses des loisirs le soir, rien pendant le sommeil ([plus haut](#all-addresses)) ; cochez un domaine pour voir ses courriels. Les dossiers d’une adresse au repos, ouverts à la main, montrent tous ses courriels : ils sont là si vous les cherchez. Voir [Heures](hours.md).

## Pas encore là {#not-there-yet}

Vider la corbeille ou les indésirables d’un coup, copier un courriel dans un dossier, l’enregistrer comme fichier, envoyer plus tard, un objet chiffré, révoquer une clé OpenPGP ou prolonger une clé gardée sur cet appareil, les noms de domaine qui en imitent d’autres. C’est prévu. Sioul n’a pas S/MIME.

## Pour aller plus loin {#going-further}

### Chercher {#searching}

Le champ en haut d’un dossier trouve un expéditeur, un destinataire ou un objet dans ce dossier. Quand il en faut plus, **Plus de critères…**, à côté, ouvre la recherche par conditions à la place des dossiers. Rien de tout cela ne se montre avant.

<figure markdown="span">
  [![La page Courriels pendant une recherche : à gauche, à la place des dossiers, « Recherche », ce qu’elle parcourt, « Toutes les conditions », puis deux conditions, De contient « no-reply » et Jour d’arrivée après une date, Ajouter une condition, Effacer et En faire un filtre… ; au milieu, « Résultats », la phrase « Les courriels de …no-reply…, arrivés après le … », combien ont été trouvés, puis les courriels, chacun avec l’endroit où il est, comme « Boîte de réception · noa@example.com ».](../assets/screens/fr/mail-search.png){ loading=lazy }](../assets/screens/fr/mail-search.png "Ouvrir l’image en grand")
  <figcaption>La recherche à la place des dossiers ; les résultats dans la liste habituelle, chacun disant où il est.</figcaption>
</figure>

- **Une condition d’abord**, Partout, avec ce que vous aviez tapé dans la recherche du dossier. **Ajouter une condition** pour une autre : l’expéditeur, les destinataires, l’objet, le texte, une pièce jointe (il y en a une, aucune, une avec un nom), le type de pièce jointe (un PDF, une image…), le jour d’arrivée, la taille, qui est l’expéditeur pour vous, une infolettre ou une liste, l’adresse, le dossier, s’il est lu, suivi ou répondu, et son thème. Majuscules et accents n’y changent rien.
- Avec deux conditions ou plus, choisissez **Toutes les conditions** ou **Au moins une condition**.
- **Les résultats** prennent la place de la liste, les plus récents d’abord, chacun disant où il est. Un courriel s’ouvre à côté comme dans un dossier : vous allez et venez entre les résultats et les courriels. Au-dessus, une phrase dit ce qui est cherché : « Les courriels de …@banque.example…, arrivés après le 3 juin, avec une pièce jointe. »
- **Partout** : chaque dossier de chaque adresse, sauf les indésirables et la corbeille, à moins de les nommer dans une condition Dossier.
- **Sur les serveurs aussi** : Sioul garde ici vos courriels récents, et fait venir les plus anciens selon la place sur le disque ; les dossiers gardés sur le serveur seulement ne sont pas ici du tout. Un instant après que vous avez fini de taper (tout de suite avec ++"Entrée"++), Sioul demande le reste à vos serveurs, et le dit : « Recherche sur les serveurs des courriels qui ne sont gardés que là-bas… », puis « 3 de plus sur les serveurs. », ou pourquoi un serveur n’a pas pu être interrogé. Ces courriels disent « sur le serveur » ; en ouvrir un le fait d’abord venir ici. Interroger un serveur ne marque rien comme lu. Un serveur tient plus aux accents que Sioul : écrivez-les comme les courriels les écrivent.
- **Effacer** revient au dossier.
- **En faire un filtre…**, à côté, fait de la recherche un filtre de courriels : son éditeur s’ouvre dans le ⚙ de la page Courriels, pour choisir ce qu’il fait de ces courriels à leur arrivée. Une fois vos filtres devenus des règles, il ouvre plutôt l’éditeur de règles, rempli avec la recherche ; la règle est enregistrée en dernier dans le tableau des règles.

Les conditions sont celles des [filtres des courriels](#filters), avec les mêmes mots.

### Filtres {#filters}

**Les filtres deviennent des règles.** Dès que chaque appareil qui partage vos règles a cette version, vos filtres deviennent des règles de la page Règles, dans le même ordre, et continuent d’agir sur le serveur à chaque relève ; cette partie du ⚙ ne contient alors qu’une ligne et un lien vers elles, et les règles peuvent aussi mettre un courriel à la corbeille ou envoyer une réponse automatique ([Règles](rules.md#on-the-server)). D’ici là, les filtres fonctionnent comme ci-dessous.

Les filtres agissent sur chaque courriel qui arrive, sur son serveur : dans un dossier, archivé, en indésirable, suivi, marqué comme lu, à la corbeille, ou avec un mot-clé. Ils sont dans le ⚙ de la page Courriels, sous **Filtres** : une seule liste pour toutes vos adresses, chaque filtre en une phrase.

<figure markdown="span">
  [![La page Courriels, ses réglages ouverts à droite, sous Filtres : un court paragraphe sur ce que font les filtres, « Montrer les filtres de : Toutes les adresses », puis quatre filtres, chacun un interrupteur et une phrase : Banque, « De contient « @banquedesberges.example.org » → dans « Archive », marqué comme lu, et aucun autre filtre » ; « Venu d’une infolettre ou d’une liste et arrivé un samedi ou dimanche → marqué comme lu » ; « De contient « @bonnes-affaires.example.com » → dans les indésirables », seulement pour noa.ferrand@example.org ; Factures, inactif et estompé ; puis Ajouter un filtre, et Les appliquer aux boîtes de réception….](../assets/screens/fr/mail-filters.png){ loading=lazy }](../assets/screens/fr/mail-filters.png "Ouvrir l’image en grand")
  <figcaption>Chaque filtre en une phrase, avec son interrupteur ; inactif, il est gardé et ne fait rien.</figcaption>
</figure>

- **Ajouter un filtre** l’ouvre sur place, avec une condition et une action. Choisissez ce que lit la condition (De, À, Cc, Répondre à, Objet, Texte, Partout, une pièce jointe, son type, qui est l’expéditeur pour vous, une infolettre ou une liste, le jour ou l’heure d’arrivée, la taille), comment elle compare (contient, ne contient pas, est, n’est pas ; avant, après, entre ; plus gros, plus petit), et ce qu’elle cherche. **Ajouter une condition** pour une autre ; à partir de deux, choisissez si **toutes les conditions sont vraies** ou si **l’une d’elles est vraie**. La casse et les accents ne comptent pas, comme dans la recherche.
- **Alors** : le déplacer dans un dossier, l’archiver, le marquer comme indésirable, le suivre, le marquer comme lu, le mettre à la corbeille, ou lui ajouter un mot-clé. **Ajouter une action** pour une autre. Les filtres ne transfèrent pas les courriels et n’y répondent pas ; une règle peut envoyer une réponse automatique ([Règles](rules.md#on-the-server)).
- **Une phrase** dit le filtre à mesure que vous le composez, et ce qui manque s’il manque quelque chose : « Choisissez le dossier où il déplace les courriels. » Chaque changement est gardé aussitôt.
- Repliés sous une ligne : **Sur quelles adresses** il agit (toutes, ou certaines), et **Une fois qu’il agit, les filtres suivants ne sont pas demandés**.
- **L’essayer sur les boîtes de réception** compte ce qu’il prend dans vos boîtes de réception maintenant, lu ou non, et en nomme quelques-uns.

<figure markdown="span">
  [![Le filtre Banque ouvert sur place sous sa phrase : son nom ; Si : De, contient, « @banquedesberges.example.org » ; Ajouter une condition ; Alors : Le déplacer dans un dossier, Archive, et Le marquer comme lu, chacun avec × ; Ajouter une action ; dépliés, Sur quelles adresses : Toutes les adresses, et Une fois qu’il agit, les filtres suivants ne sont pas demandés, cochés tous les deux ; L’essayer sur les boîtes de réception, Terminé, Supprimer ce filtre ; puis « Dans vos boîtes de réception, il prend un des 28 courriels. » et le courriel qu’il prend.](../assets/screens/fr/mail-filter-editor.png){ loading=lazy }](../assets/screens/fr/mail-filter-editor.png "Ouvrir l’image en grand")
  <figcaption>Un filtre ouvert : sa condition, ses actions, et ce qu’il prend dans vos boîtes de réception maintenant.</figcaption>
</figure>

- **Chaque filtre** de la liste a son interrupteur (inactif, il est gardé et ne fait rien), sa phrase, ▴ et ▾ pour le demander plus tôt ou plus tard, et le crayon pour le modifier. **L’ordre** compte : le premier filtre qui déplace un courriel décide où il va. Avec plusieurs adresses, **Montrer les filtres de** montre ceux d’une adresse.
- **Quand ils agissent** : sur les nouveaux courriels qui arrivent non lus dans une boîte de réception, une fois, sur celui de vos appareils qui les relève le premier (l’appareil dont vous vous servez, votre téléphone en arrière-plan, `sioul watch` sur un ordinateur) ; vos autres appareils n’y touchent plus ensuite. Si cet appareil s’arrête en chemin (fermé, sans batterie), un autre termine le travail dix minutes plus tard. Vos filtres vont sur vos autres appareils avec vos réglages.
- **Ce qu’ils ne touchent jamais** : les courriels que le Porche met de côté, un code que vous avez demandé, ce que votre filtre à indésirables a retenu. Rien n’est supprimé pour de bon : la corbeille le garde.
- **Pas annoncé** : un courriel qu’un filtre sort de la boîte de réception, ou marque comme lu, n’est pas notifié, et n’attend pas sur le Porche. Quand un filtre ne peut pas agir sur un courriel (un dossier manquant, le serveur qui refuse), le courriel est notifié comme tout nouveau courriel, et la ligne d’état dit pourquoi.
- **Les appliquer aux boîtes de réception…** les applique à tout ce qui est dans vos boîtes de réception maintenant, les courriels lus aussi. Sioul dit d’abord ce qui changerait ; **Les appliquer maintenant** le fait au bout de dix secondes, avec **Annuler**.

<figure markdown="span">
  [![Sous les filtres, après Les appliquer aux boîtes de réception… : « Dans vos boîtes de réception, un courriel changerait, lu ou non. Les codes que vous avez demandés, les courriels mis de côté et ce que votre filtre à indésirables a retenu restent comme ils sont. », puis chaque filtre qui agirait avec son nombre, « Un courriel : Banque (De contient …) », et deux boutons, Les appliquer maintenant et Pas maintenant.](../assets/screens/fr/mail-filters-run.png){ loading=lazy }](../assets/screens/fr/mail-filters-run.png "Ouvrir l’image en grand")
  <figcaption>Les appliquer aux boîtes de réception : ce qui changerait est dit d’abord.</figcaption>
</figure>

- **Depuis une recherche** : **En faire un filtre…**, à côté du bouton Effacer de la recherche, fait un filtre de ses conditions et l’ouvre à la fin de la liste, pour que vous choisissiez ce qu’il fait.

### Votre clé sur une clé de sécurité {#your-key-on-a-security-key}

Votre clé OpenPGP peut rester sur une clé de sécurité (une YubiKey, une Nitrokey), qui signe et déchiffre elle-même et ne donne jamais la clé. Elle se met en place dans [Comptes ▸ Clé de sécurité](accounts.md#security-key).

Un courriel que votre clé de sécurité signe est signé quand vous appuyez sur **Envoyer**, avant les dix secondes d’**Annuler** : un bandeau en bas de la fenêtre d’écriture demande le code PIN de la clé, et dit combien d’essais il reste quand certains ont été perdus ; puis, quand la clé demande un toucher, il dit de la toucher maintenant et de garder le doigt dessus une seconde ou deux, car la clé attend environ quinze secondes et un toucher bref n’est souvent pas pris. Non branchée, il le dit, et reprend dès qu’elle arrive. **Envoyer sans signature** et **Pas maintenant** restent là tout du long, et **Annuler** jette le courriel signé et rouvre le brouillon. Sur un ordinateur, le code PIN reste en mémoire quinze minutes après son dernier usage, jamais écrit ni journalisé nulle part ; il est oublié quand vous retirez la clé, fermez Sioul, ou choisissez **Oublier le code PIN maintenant** dans Comptes.

Un courriel chiffré pour votre clé de sécurité n’est jamais ouvert parce qu’il est affiché : la ligne sous l’expéditeur dit « Chiffré pour votre clé de sécurité », avec **Ouvrir avec votre clé de sécurité**. Une fois ouvert, il s’ouvre de nouveau sans la clé, ses pièces jointes aussi, jusqu’à la fermeture de Sioul.

Sur Android, le bandeau demande d’abord le code PIN, tapé à chaque usage et jamais gardé, puis la clé : tenue à plat contre le dos du téléphone ou de la tablette (NFC) ou branchée sur son port USB-C, jusqu’à ce que Sioul dise que c’est fait ([Comptes](accounts.md#security-key)). Là, elle n’est testée qu’avec une carte de remplacement.

### Les réglages {#settings}

Le ⚙ en haut de la page Courriels :

- **Photos de Gravatar à côté des personnes qui écrivent** : actif sauf si vous l’éteignez. Gravatar apprend l’empreinte (hachage) de chaque adresse demandée, et voit votre connexion (son adresse, l’heure), jamais ce que disent les courriels.
- **Photos venues du web** : seulement en Wi-Fi ou sur un autre réseau non limité (tel quel), ou sur tout réseau.
- **Images dans les courriels** : demander d’abord (tel quel), toujours les charger, ou jamais. *Demander* montre la ligne au-dessus du texte d’un courriel et charge ses images quand vous le dites, ou tout de suite pour un expéditeur pour qui vous avez choisi **Toujours pour cet expéditeur**, tant que ses courriels sont vérifiés : un courriel qui ne l’est pas, même s’il montre la même adresse, demande à nouveau. *Toujours* les charge à l’ouverture du courriel, sur les réseaux que permet **Photos venues du web** (sur un réseau limité, tel quel, la ligne les propose plutôt). Le courrier falsifié, le courrier dont l’expéditeur n’est pas prouvé, le spam (celui de votre propre filtre, même laissé là où il est), le courrier hostile, le courrier mis de côté et celui des Indésirables ou de la Corbeille demandent quand même, quels que soient le réglage et l’expéditeur. *Jamais* dit combien il y en a et n’en charge aucune. En dessous, **Expéditeurs dont les images se chargent** liste ceux pour qui vous avez choisi **Toujours pour cet expéditeur** ; × en retire un. Les images qu’un courriel porte s’affichent dans tous les cas, et les images marquées minuscules ou cachées ne se chargent jamais.
- **Thèmes** : vos thèmes, à renommer ou retirer, les thèmes que Sioul connaît, et les groupes remarqués par Sioul ([plus haut](#topics)).
- **Listes quittées** : chaque liste quittée depuis un courriel, quand et comment, dès qu’il y en a une ; et la ligne qui quitte les listes des courriels que vous dites indésirables, quand il y en a ([plus haut](#unsubscribing)).
- **Quand vous dites Indésirable, quitter aussi sa liste si elle propose le désabonnement en un clic**, sous Votre filtre à indésirables : activé tant que vous ne le décochez pas ([plus haut](#unsubscribing)).
- **Filtres** : ce qui est fait aux courriels qui arrivent, sur leur serveur, selon des conditions ([plus haut](#filters)).
- **Votre filtre à indésirables** : plus bas.

Le rythme auquel le courrier est relevé (pour toutes les adresses, en haut de Vos comptes, et pour chacune sur sa fiche) et les réglages propres à chaque adresse (à quoi elle sert, jusqu’où elle remonte, sa protection) sont dans [Comptes](accounts.md#your-accounts) ; la lecture des courriels (police, taille, interligne), dans [Paramètres ▸ Affichage](settings.md#display).

**Le courrier chaque minute**, dans la carte Ce qui vous joint maintenant (le bouton au bout de la ligne d’état), relève chaque dossier de chaque adresse toutes les minutes, et ouvre le Porche comme le fait **Montrer tous les courriels maintenant**, pour un code ou un mot de passe que vous attendez, jusqu’à la fin des heures où vous l’avez coché (une heure, coché la nuit) ([Temps réel](porch.md#real-time)).

#### Votre filtre à indésirables {#your-own-spam-filter}

Sous **Votre filtre à indésirables**, dans le ⚙ de la page Courriels. Il ne juge que les courriels des inconnus, jamais ceux de quelqu’un que vous connaissez, un code que vous avez demandé, les courriels d’un projet ni les vôtres. Ce qu’il fait sur le Porche : [Les indésirables, et votre propre filtre](porch.md#spam-and-your-own-filter).

<figure markdown="span">
  [![Les réglages de la page Courriels, « Votre filtre à indésirables » : Ce qu’il fait de chaque avis, trois rangées de boutons ronds, Probablement indésirable, Peut-être indésirable et Probablement pas indésirable, chacune avec Déplacer dans les indésirables, Signaler seulement et Ne rien faire ; Ce qu’il fait du courriel prouvé, une rangée, Courriel prouvé que votre fournisseur dit indésirable, avec Ramener, Signaler seulement et Ne rien faire ; l’interrupteur Quand vous dites Indésirable, quitter aussi sa liste si elle propose le désabonnement en un clic ; Indésirable à partir de, un curseur à 95 % ; Peut-être indésirable à partir de, à 50 % ; Son apprentissage : « En service : appris par noa-bureau le mardi 6 octobre, sur 4 210 courriels légitimes et 655 indésirables », ce qu’il a mesuré alors, Entraîner maintenant et ce qu’il fait, puis l’interrupteur Apprendre ici, une fois par semaine, pendant que cet appareil charge et reste inactif, et ses deux réseaux.](../assets/screens/fr/settings-spam.png){ loading=lazy }](../assets/screens/fr/settings-spam.png "Ouvrir l’image en grand")
  <figcaption>Ce qu’il fait de chaque avis, ses deux seuils, et son apprentissage.</figcaption>
</figure>

- **Ce qu’il fait de chaque avis** : pour ce qu’il trouve **probablement indésirable**, **peut-être indésirable** et **probablement pas indésirable**, l’un des trois :
    - **Déplacer dans les indésirables** : à son arrivée, le courriel va dans le dossier Indésirables de son adresse, **sur le serveur**, où vos autres logiciels de courriel le voient aussi ; il attend sur le Porche, dans **Retenu par votre filtre à indésirables**, où **Pas indésirable** le ramène dans la boîte de réception. Seulement les courriels qui arrivent : ce qui est déjà dans la boîte de réception y reste, signalé ;
    - **Signaler seulement** : il reste où il est, signalé, et y attend aussi. Sa marque se voit aussi dans Courriels : à côté de son objet dans son dossier, et dans Toutes les adresses, où le probablement et le peut-être indésirable sont sous **Indésirables** et le probablement pas indésirable reste dans la liste, marqué ;
    - **Ne rien faire** : il va dans sa file, comme tout courriel.

    Tant que vous n’avez pas choisi : le probablement indésirable et le douteux signalés, rien pour le reste. Rien de ce qu’il signale ou déplace ne donne jamais de notification, sur aucun appareil.
- **Ce qu’il fait du courriel prouvé** : le courriel dont Sioul a prouvé l’expéditeur, d’un domaine avec lequel vous avez affaire (vous lui avez écrit ; il est dans vos carnets d’adresses, vos sites ou vos contrats ; vous avez gardé de ses courriels, ou dit **Pas indésirable** à l’un d’eux ; chez un fournisseur de boîtes que des millions utilisent, comme Gmail, l’adresse même avec laquelle vous avez eu affaire), n’est jamais mis de côté sur le seul avis de votre fournisseur : sur le Porche, il va dans sa propre file, marqué « Votre fournisseur l’a marqué comme indésirable. », et aucun filtre ne le déplace de lui-même dans les indésirables (le vôtre le signale, tout au plus). La preuve seule dit peu, car la plupart des indésirables passent aussi les vérifications : il faut aussi avoir affaire au domaine. Pour **Courriel prouvé que votre fournisseur dit indésirable**, qui attend dans le dossier des indésirables de votre fournisseur, l’un des trois :
    - **Ramener** (tant que vous n’en choisissez pas un autre) : à son arrivée, il revient dans la boîte de réception, avec **Annuler** pendant dix secondes ; **Annuler** le laisse dans les indésirables pour de bon, sur chaque appareil. Pendant que quelque chose que vous avez fait attend son propre **Annuler**, il est ramené tout de suite, sans prendre cet **Annuler**. Seulement le courriel venu dans les deux dernières semaines, et jamais celui que vous avez remis vous-même dans les indésirables ou dit indésirable ;
    - **Signaler seulement** : il reste dans les indésirables, et se voit dans Toutes les adresses parmi vos courriels, marqué « Votre fournisseur l’a mis dans les indésirables. » ;
    - **Ne rien faire** : il reste où votre fournisseur l’a mis.

    **Pas indésirable** sur un courriel prouvé fait de son domaine un domaine avec lequel vous avez affaire : avec **Ramener**, les autres courriels prouvés de ce domaine qui attendent dans un dossier des indésirables reviennent aussi, sous le même **Annuler**, et une ligne dit combien. Votre dernier mot l’emporte : dites **Indésirable** au courriel d’un domaine, et vous n’avez plus affaire à lui jusqu’à ce que vous disiez de nouveau **Pas indésirable**. Votre filtre n’apprend pas comme indésirable le courriel prouvé d’un dossier des indésirables tant que vous ne l’avez pas dit.
- **Indésirable à partir de** : à quel point il doit être sûr pour dire probablement indésirable le courriel d’un inconnu, 95 % sauf si vous le changez. Plus haut : moins de vos courriels pris pour indésirables, plus d’indésirables laissés passer.
- **Peut-être indésirable à partir de** : de là jusqu’à l’autre, le courriel d’un inconnu est peut-être indésirable ; en dessous, probablement pas ; 50 % sauf si vous le changez. Chaque curseur s’arrête avant l’autre : « peut-être » reste sous « indésirable ».
- **Son apprentissage**, sur chacun de vos appareils, votre téléphone aussi : à la main avec **Entraîner maintenant**, et de lui-même une fois par semaine (plus bas). Chaque appareil apprend de son propre téléchargement de vos courriels, et garde sa table pour lui. **Entraîner maintenant** nomme les adresses dont il apprend, et l’appuyer est votre accord, pour chacune (les conditions de Microsoft le demandent pour une adresse Microsoft) : Sioul garde la liste des adresses nommées lors de votre dernier appui, et le réentraînement de lui-même, comme celui que lance un agent d’IA, n’apprend d’une adresse Microsoft que si elle y figure. Il n’apprend jamais d’une adresse Microsoft professionnelle ou scolaire, que la phrase nomme à part. Il télécharge ce dont l’apprentissage a besoin, de chaque dossier de chaque adresse sauf la corbeille, les brouillons et les envoyés (les en-têtes, le nom des pièces jointes et le début de chaque texte, jamais les pièces jointes elles-mêmes), sans rien changer sur le serveur, puis apprend de vos courriels : vos dossiers des indésirables lui apprennent le plus ; ce qu’il a retenu lui-même compte tel quel (ce qu’il a déplacé ou trouvé probablement indésirable, comme indésirable ; un peut-être indésirable, seulement une fois que vous l’avez dit) ; et ce que vous avez dit indésirable ou pas, sur chacun de vos appareils, l’emporte toujours. La première fois est longue. Pendant ce temps, il dit où il en est (« Courriels téléchargés : 1 200 sur environ 15 000 », puis chaque étape), et Sioul reste utilisable ; **Arrêter** garde ce qui est venu, et la fois suivante reprend de là. Sa nouvelle table ne remplace celle en service que si elle ne prend pas plus de vos courriels pour indésirables. Dessous, le dernier apprentissage : quand, si sa table a remplacé celle en service et pourquoi, sur combien de courriels, et sur vos courriels les plus récents, quelle part en a été prise pour indésirable et quelle part des indésirables a été repérée, chacune avec sa marge ; puis ce dont il apprend, la place qui reste sur le disque, et l’apport extérieur que vous avez importé, s’il y en a, avec ce que le filtre y a mesuré.
- **Apprendre ici, une fois par semaine, pendant que cet appareil charge et reste inactif** : actif tant que vous ne le désactivez pas, sur chaque appareil, votre téléphone aussi ; l’interrupteur propre à cet appareil, qui ne voyage jamais. Une fois par semaine au plus après le dernier apprentissage, à la main ou de lui-même ; jamais sur batterie ni en économie d’énergie, seulement quand personne ne s’en sert (un ordinateur : 15 minutes sans personne, ou sa session verrouillée ; Android : son écran éteint), jamais pendant une session de concentration, jamais quand la batterie dépasse 40 °C. Il tourne à la priorité la plus basse, sur la moitié du processeur, et apprend le filtre à indésirables, puis vos thèmes. Débranché, en économie d’énergie ou plus chaud que 40 °C pendant qu’il tourne, il s’arrête et réessaie à la prochaine occasion, sans rien dire pour la chaleur. Un apprentissage qui dure plus de 30 minutes s’arrête, et cet appareil se sert alors des tables de vos appareils qui apprennent ; l’interrupteur reste actif, et il réessaie quand votre courrier a beaucoup changé, ou quand vous le demandez : le Porche le dit une fois, avec **Réessayer**. Le désactiver, ou **Arrêter**, arrête un apprentissage en cours, celui d’un appareil Android en arrière-plan aussi. Le premier apprentissage sur un appareil qui n’a pas de table dit une fois sur le Porche qu’il apprend, puis combien de temps il a pris. Sinon il ne vous le dit jamais : une ligne sous l’interrupteur dit quand il a appris de lui-même la dernière fois, et si sa table a remplacé celle en service. Sur un ordinateur, il a pris environ une minute sur une vraie boîte ; sur un téléphone lent, quatre minutes et demie. Sur Android, il tourne dans le service d’arrière-plan de Sioul : **Garder ce téléphone à jour en arrière-plan**, dans Paramètres ▸ Appareils, la carte de ce téléphone, **« Ne pas déranger » sur ce téléphone** ([La carte d’un téléphone](settings.md#this-phone)), doit être actif.
- **Télécharger ses courriels sur tout réseau**, ou **Seulement en Wi-Fi ou sur un autre réseau non limité** : le choix propre à cet appareil, tout réseau sauf si vous le changez. Limité aux réseaux non limités, l’apprentissage de lui-même attend sur un réseau limité (données mobiles, partage de connexion d’un téléphone), et **Entraîner maintenant** y apprend de ce qu’il a. Là où le système ne dit pas si un réseau est limité (Windows, macOS), il compte comme non limité.
- **L’apport extérieur** : des courriels étiquetés ailleurs (les archives d’un ancien filtre), importés une fois sur cet ordinateur avec `sioul spam import <fichier>`, donnent au filtre plus de mots à apprendre et une référence pour le mesurer ; ils restent sur cet ordinateur, à part de vos courriels, et `sioul spam import --remove <nom>` les retire. Son format : [les notes des développeurs, « Outside material » (en anglais)](https://sioul.aurelienpierre.com/dev/spam-filter.html#outside-material).

Ce qu’il fait de chaque avis et les seuils voyagent vers vos autres appareils avec vos réglages ; **Apprendre ici** et ses réseaux restent propres à chaque appareil. Ce que l’apprentissage lit, et ce qu’il garde : [Vie privée et sécurité](privacy-security.md#your-own-spam-filter).

**Les marques d’objet de votre fournisseur.** Un filtre en chemin peut écrire une marque devant l’objet d’un courriel qu’il juge indésirable : `***SPAM***`, `[SPAM]`, `{Spam?}`, `***Potentiel-SPAM***`, `***UNCHECKED***`. Sioul montre l’objet sans elle partout : dans la liste, la lecture et son titre, le Porche, une recherche, une notification, ce que lit un agent d’IA, et le « Re : » de votre réponse, pour qu’une réponse ne renvoie jamais la marque. Le courriel la garde, et vos règles comme votre propre filtre lisent l’objet tel qu’il est venu ; la lecture la dit là où sont les vérifications du bouclier : « Le filtre de votre fournisseur a écrit « `***SPAM***` » devant son objet. » Une marque plus loin dans l’objet est celle de l’expéditeur et reste, comme `[EXTERNAL]`, qui signale un expéditeur extérieur à une organisation. Les marques que Sioul connaît, en anglais, français, allemand, espagnol, italien, portugais et néerlandais, sont dans [Paramètres ▸ Mots](settings.md#words), sous **Les marques d’objet de votre fournisseur**, où vous ajoutez celle de votre fournisseur telle qu’elle s’affiche ; `_SCORE_` tient lieu d’un score.

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

**Les thèmes sont des mots sur votre courrier, jamais des endroits où il va.** Classer à la main coûte et échoue : dans les comptes Gmail personnels, environ la moitié des libellés créés finissent avec moins de trois conversations (Grevet et al. 2014), et retrouver un courriel par les dossiers prenait plus de temps que le chercher, sans que les grands classeurs en retrouvent davantage (Whittaker et al. 2011). Un thème est donc un filtre sur la même boîte, un mot sur la ligne et une condition de recherche : un mot erroné ne coûte rien tant que le courriel reste où il était, et une conversation reste entière.

**Un thème est d’abord son nom ; la couleur reste un choix.** Par défaut, un thème est son nom, de la couleur du texte. Une icône aide qui lit les formes plus vite que les mots, et n’est jamais seule ; une couleur, c’est à vous de l’ajouter, pour que les couleurs qui veulent déjà dire quelque chose (celle d’une adresse, d’un calendrier) gardent leur sens.

**Ils partent de ce que vous avez déjà.** Vos dossiers et les catégories de vos contacts disent le mieux quels thèmes vous tenez, et les expéditeurs que Sioul peut prouver portent l’essentiel d’un thème : un tri du courrier en ligne plaçait la plupart des messages d’après leur seul expéditeur (Grbovic et al. 2014). Les premiers thèmes viennent donc de vos dossiers, de vos catégories et des expéditeurs d’une banque, des impôts ou d’une mutuelle que Sioul connaît ; votre mot sur un courriel ou un expéditeur passe d’abord, et rien ne vous demande de vérifier quoi que ce soit.

**Le modèle attend le courrier, et ne bouge jamais ce que vous voyez.** Un thème est appris une fois qu’il a 20 courriels de 3 expéditeurs, ou 50 d’un seul organisme ; en deçà, vos mots et ses règles le rangent. Chaque semaine, une nouvelle table ne remplace celle en service que si elle ne fait pas moins bien sur le courrier le plus récent, thème par thème, et change moins de 2 % des thèmes déjà affichés : rien ne bouge sous vos yeux. Un doute ne s’affiche que sous le filtre de son thème, en « Peut-être », et ne compte jamais comme étiquette ; les avis sûrs de Sioul comptent pour moitié, jamais plus que les autres exemples d’un thème, comme les verdicts de son filtre anti-spam comptent tant que vous ne les corrigez pas.

**Le courrier attend ses heures, et rien n’est compté.** Relever ses courriels à quelques moments fixes a fait baisser le stress quotidien dans un essai randomisé (Kushlev et Dunn 2015), et la seule attente de devoir lire ses courriels de travail le soir nuit, qu’on les lise ou non (Becker et al. 2021). **Toutes les adresses** montre donc ce que vos heures apportent, les adresses du travail se reposent en dehors des heures de travail, et aucun compte ni aperçu ne vous tire vers elles.

**Votre propre filtre.** Les filtres qui apprennent dans une seule boîte ont fait environ cent fois mieux que ceux entraînés sur le courrier d’autres personnes (Cormack 2008 ; Sculley et Wachman 2007), et 89 % du courrier indésirable passe SPF, DKIM ou DMARC (Cloudflare 2023). Votre filtre apprend donc sur chacun de vos appareils, de votre courrier et de votre mot, ne déplace rien tant que vous n’avez pas choisi, et un expéditeur prouvé ne suffit jamais à faire revenir un courriel des indésirables : il y faut aussi vos échanges avec ce domaine.

**La marque de votre fournisseur reste hors de vue, et consignée.** Une marque comme `***SPAM***` est le verdict de votre fournisseur, écrit dans l’objet de l’expéditeur ; Sioul dit son propre verdict avec ses propres mots, calmement, si bien que la marque ne fait que crier, et renvoyée dans une réponse, elle dirait à l’expéditeur comment son courriel a été jugé. La marque casse aussi la signature de l’expéditeur sur l’objet, que la vérification de Sioul répare en l’enlevant. Les vues la laissent donc de côté, et la lecture la garde comme preuve, à côté des vérifications.

**Chaque appareil apprend de son côté.** Un apprentissage de la semaine a pris 67,5 secondes sur un ordinateur et 4,5 minutes sur un téléphone lent (mesure de Sioul, 7 novembre 2026) : aucun appareil n’attend qu’un autre apprenne, et votre téléphone apprend quand il est le seul appareil dont vous vous servez. Seuls vos mots voyagent, pour que chaque appareil apprenne de la même vérité ; vos thèmes s’apprennent de la même façon partout, pour que deux appareils qui ont les mêmes courriels devinent les mêmes thèmes. Une garde plutôt qu’un test préalable : un apprentissage de plus de 30 minutes s’arrête, et cet appareil se sert des tables des appareils qui apprennent, comme un nouvel appareil le fait jusqu’à son premier apprentissage ; un téléphone de 2025 apprend environ 12 000 courriels dans ce temps. Vos thèmes n’apprennent que de vos mots et de vos règles, jamais de leurs propres suppositions, et restent ainsi pareils sur chaque appareil. Tant qu’un de vos appareils n’apprend pas (désactivé, nouveau, un Sioul plus ancien), la table la plus récente va vers lui ; il ne perd jamais celle qu’il a.

**Les images du réseau vous attendent.** Une image chargée depuis le serveur de l’expéditeur dit à ce serveur quand le courriel a été ouvert, depuis quelle adresse réseau, et souvent par qui, puisque son adresse peut porter la vôtre : c’est à cela que sert une image de pistage. Les images qu’un courriel irait chercher attendent donc que vous le demandiez, pour ce courriel ou pour un expéditeur en qui vous avez confiance, et ce choix est un réglage, expliqué, plutôt qu’un verrou. Les images qu’un courriel marque comme minuscules (un ou deux pixels de côté) ou cache par leur propre style ne servent qu’à signaler l’ouverture, et sont laissées de côté, même quand vous chargez toutes les images. Une image de pistage qui ne dit pas sa taille, ou qu’un élément autour d’elle cache, ne se reconnaît qu’une fois chargée : elle vient quand vous chargez les images, ou sous *Toujours*, et n’est alors pas affichée. Les images sont chargées par une connexion chiffrée, 48 au plus par courriel, et jamais d’elles-mêmes pour le courrier falsifié, le spam ou le courrier hostile, ni pour celui des Indésirables ou de la Corbeille : là, vous les demandez pour ce courriel, comme Sioul ne demande jamais au web la photo de l’expéditeur d’un tel courriel.

**Chiffrer, pour que les lettres reviennent.** Les portails ont reporté sur les personnes le travail de suivre le courrier officiel, et leurs bases ont été piratées (Défenseur des droits 2022 ; CNIL 2025). Le courrier chiffré pour votre clé, gardée dans votre trousseau ou sur une clé de sécurité, est ce qui permet à ces lettres de revenir dans votre boîte ([pourquoi](privacy-security.md#why-sioul-encrypts-mail)).

Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 1, 21, 35, 37, 61 et 74.

## Comparé à d’autres applications {#compared-with-other-apps}

En octobre 2026, d’après la documentation de chaque application ; les deux lignes sur une seule liste de toutes vos adresses, en novembre.

✓ documenté · en partie, avec une note · ✗ introuvable dans la documentation de l’application (pour Sioul : pas fait) · ? pas confirmé · — sans objet.

Thunderbird est le logiciel libre de courriel pour ordinateur, avec une application Android ; Gmail, Outlook et Apple Mail sont les plus utilisés ; Proton Mail est la référence des courriels chiffrés ; FairEmail, une application Android libre qui montre les vérifications de chaque courriel, rejoint le tableau technique.

=== "Au quotidien"

    | | Sioul | Thunderbird | Gmail | Outlook | Apple Mail | Proton Mail |
    |---|---|---|---|---|---|---|
    | Dit sur chaque courriel s’il vient vraiment de son expéditeur | ✓ | ✗¹ | en partie² | en partie³ | ✗⁴ | en partie⁵ |
    | Met de côté un expéditeur qui emprunte le nom d’une banque ou d’une marque | ✓⁶ | ✗⁷ | en partie⁸ | en partie⁹ | ✗ | en partie¹⁰ |
    | Images et autres contenus distants pas chargés tant que vous ne le demandez pas | ✓¹¹ | ✓ | en partie¹² | en partie¹³ | en partie¹⁴ | en partie¹⁵ |
    | Pièces jointes analysées contre les virus | ✓¹⁶ | en partie¹⁷ | ✓¹⁸ | ✓¹⁸ | ✗¹⁹ | en partie²⁰ |
    | Un filtre à indésirables qui apprend de vos courriels, sur votre appareil | ✓²¹ | ✓ | ✗¹⁸ | ✗¹⁸ | en partie²² | ✗¹⁸ |
    | Filtres de courriels | ✓²³ | ✓ | ✓²⁴ | en partie²⁵ | en partie²⁶ | ✓²⁷ |
    | Cherche dans chaque dossier, et sur le serveur les courriels absents de l’appareil | ✓ | ✓ | ✓ | ✓ | en partie²⁸ | en partie²⁹ |
    | Se désabonner en un clic | ✓³⁰ | en partie³¹ | ✓ | en partie³² | en partie³³ | ✓ |
    | Annuler l’envoi | ✓³⁴ | ✗ | ✓³⁵ | ✓³⁶ | ✓³⁷ | ✓³⁸ |
    | Envoi programmé, rappel plus tard | ✗³⁹ | en partie⁴⁰ | ✓ | ✓⁴¹ | ✓ | ✓⁴² |
    | Courriels signés et chiffrés | ✓⁴³ | ✓⁴⁴ | en partie⁴⁵ | en partie⁴⁶ | en partie⁴⁷ | ✓⁴⁸ |
    | Adresses Outlook.com, Hotmail et Microsoft 365 | en partie⁴⁹ | ✓ | en partie⁵⁰ | ✓ | ✓ | ✗⁵¹ |
    | Des thèmes que vous nommez, mots discrets sur votre courrier, jamais un dossier | ✓⁵² | en partie⁵³ | en partie⁵⁴ | en partie⁵⁵ | en partie⁵⁶ | ? |
    | Les apprend de votre courrier, sur vos appareils | ✓⁵⁷ | ✗ | ✗⁵⁴ | ✗⁵⁵ | en partie⁵⁶ | ? |
    | Une seule liste du courrier de toutes vos adresses, sur un ordinateur | ✓⁵⁸ | ✓⁵⁹ | en partie⁶⁰ | en partie⁶¹ | ✓⁶² | ✗⁶³ |
    | La même liste sur un téléphone | ✓⁵⁸ | en partie⁶⁴ | ✓⁶⁵ | ✓⁶⁶ | ?⁶⁷ | ✗⁶³ |

    1. Thunderbird : seulement par une extension (DKIM Verifier) ; rien sur Android.
    2. Gmail : un point d’interrogation sur un courriel qui n’est pas authentifié, et « Envoyé par » et « Signé par » dans ses détails, sur un ordinateur et sur Android ; pas sur un iPhone ni un iPad.
    3. Outlook : un « ? » dans l’image de l’expéditeur quand il ne peut pas le vérifier, et « via » quand l’expéditeur réel est un autre.
    4. Apple Mail n’affiche rien ; iCloud Mail vérifie SPF et DKIM, et applique DMARC, sur les serveurs d’Apple.
    5. Proton Mail : un avertissement quand un courriel échoue aux vérifications de son domaine ; rien n’est dit quand il les passe.
    6. Sioul : une cinquantaine de marques et de services publics, français pour la plupart, et vos propres domaines, comparés à travers leurs lettres qui se ressemblent ; les noms de domaine qui en imitent d’autres ne sont pas encore vérifiés.
    7. La détection des escroqueries de Thunderbird vérifie les liens (un texte qui nomme un autre site que celui du lien), pas les noms.
    8. Gmail : une adresse « très semblable à celle d’un expéditeur connu » est l’une des raisons d’un indésirable ; un bandeau avertit d’une escroquerie envoyée depuis l’un de vos contacts.
    9. Outlook : seulement avec Defender pour Office 365, pour les entreprises.
    10. Proton Mail : PhishGuard signale les « adresses peut-être usurpées » ; la confirmation des liens avertit des lettres qui se ressemblent dans les liens.
    11. Sioul : demande d’abord, pour le courriel ou pour son expéditeur (un réglage peut les charger toujours, ou jamais) ; les images marquées minuscules ou cachées ne se chargent jamais. Sioul les charge lui-même, sans intermédiaire, si bien que le serveur de l’expéditeur voit votre adresse réseau une fois que vous les demandez.
    12. Gmail affiche les images tout de suite, par les serveurs de Google, qui cachent votre appareil et l’endroit où vous êtes ; un réglage le fait demander d’abord.
    13. Outlook : Outlook.com les charge par le relais de Microsoft ; Outlook classique et les applications pour téléphone peuvent les bloquer.
    14. Apple Mail les charge de façon privée, par deux relais (Protection de la confidentialité dans Mail), ou, sur un Mac, les bloque si vous le choisissez.
    15. Proton Mail les charge par son relais et retire les traqueurs connus.
    16. Sioul : l’antivirus de votre ordinateur (Microsoft Defender sous Windows ; ClamAV sous Linux et macOS, s’il est installé) ; Android n’en a pas, et Sioul dit que le fichier n’a pas été vérifié.
    17. Thunderbird laisse cela à l’antivirus de l’ordinateur, à qui il permet de mettre un courriel en quarantaine.
    18. Sur les serveurs du fournisseur.
    19. macOS vérifie un programme la première fois qu’il est ouvert.
    20. Proton Mail : sur ses serveurs, pour les courriels qui ne sont pas chiffrés de bout en bout.
    21. Sioul apprend sur chaque appareil, le téléphone aussi, quand vous le demandez et de lui-même une fois par semaine pendant qu’il charge, la première fois comprise.
    22. Apple Mail sur un Mac apprend de ce que vous marquez comme indésirable ou non ; sur un iPhone, les serveurs d’iCloud filtrent les courriels iCloud.
    23. Les filtres de Sioul ne transfèrent pas les courriels et n’y répondent pas.
    24. Les filtres de Gmail se créent sur un ordinateur.
    25. Le nouvel Outlook n’applique aucune règle aux comptes Gmail, Yahoo ou iCloud.
    26. Apple Mail : des règles sur un Mac ; sur un iPhone, seulement les règles d’iCloud, pour les adresses iCloud.
    27. Proton Mail : un seul filtre actif avec l’offre gratuite ; des filtres Sieve aussi.
    28. Apple Mail cherche dans chaque boîte ; la recherche sur le serveur n’est pas dans sa documentation.
    29. Proton Mail ne cherche dans le texte des courriels qu’après avoir construit un index local, dans un navigateur.
    30. Sioul le refuse pour les courriels falsifiés, les indésirables et les noms empruntés, pour ne jamais confirmer votre adresse à un expéditeur qui ment.
    31. Thunderbird : une entrée de menu écrit le courriel que demande la liste ; pas de « en un clic ».
    32. Outlook : la page Abonnements d’Outlook.com.
    33. Apple Mail : un bandeau sur un Mac ; sur un iPhone, le nettoyage d’iCloud Mail, pour les adresses iCloud.
    34. Sioul : dix secondes, non réglables.
    35. Gmail : de 5 à 30 secondes.
    36. Outlook : jusqu’à 30 secondes ; jusqu’à 120 sur un Mac.
    37. Apple Mail : 10 secondes par défaut, jusqu’à 30, ou désactivé.
    38. Proton Mail : de 0 à 20 secondes, 10 par défaut.
    39. Sioul : prévu.
    40. Thunderbird : « Envoyer plus tard » garde le courriel dans la boîte d’envoi jusqu’à ce que vous l’envoyiez ; pas de rappel plus tard.
    41. Outlook : l’envoi programmé ne fonctionne pas pour les comptes IMAP ou POP.
    42. Proton Mail : des heures de votre choix avec les offres payantes.
    43. Sioul : OpenPGP, votre clé dans votre trousseau ou sur une clé de sécurité ; l’objet reste lisible.
    44. Thunderbird : OpenPGP et S/MIME.
    45. Gmail : S/MIME et chiffrement côté client avec certaines offres Workspace ; pas d’OpenPGP.
    46. Outlook : S/MIME avec un certificat, en général fourni par votre organisation, et « Chiffrer » pour les abonnés Microsoft 365 Personnel et Famille ; pas d’OpenPGP.
    47. Apple Mail : S/MIME, sur un Mac et sur un iPhone ou un iPad géré par une organisation ; pas d’OpenPGP.
    48. Proton Mail : de bout en bout entre adresses Proton ; OpenPGP ou un mot de passe avec les autres.
    49. Sioul : connecté sur la page de Microsoft elle-même ; pas encore essayé avec un vrai compte Microsoft. Une adresse professionnelle ou scolaire peut demander l’approbation de son organisation.
    50. Gmail : dans ses applications pour téléphone ; Gmail sur le web cesse de relever les autres comptes en janvier 2027.
    51. Proton Mail : les adresses Proton ; un compte Gmail peut s’y relier.
    52. Sioul : un thème par courriel, d’après vos dossiers, les catégories de vos contacts, les expéditeurs d’une banque, des impôts ou d’une mutuelle qu’il connaît, et votre propre mot sur un courriel ou un expéditeur ; un filtre, un mot sur la ligne et une condition de recherche.
    53. Thunderbird : des étiquettes données à la main, sur un ordinateur ; elles n’atteignent vos autres appareils, en mots-clés IMAP, que si le serveur les garde ; aucune sur Android.
    54. Gmail : cinq onglets fixes (Principale, Promotions, Réseaux sociaux, Notifications, Forums), triés sur les serveurs de Google (« You can't create custom categories ») ; des libellés à la main ou par filtre.
    55. Outlook : Prioritaire et Autres, triés sur les serveurs de Microsoft ; des catégories à la main, pour les comptes Exchange.
    56. Apple Mail : quatre catégories fixes depuis iOS 18.2 (Principal, Transactions, Mises à jour, Promotions), triées sur l’appareil et corrigées par expéditeur ; aucune que vous nommez.
    57. Sioul : appris une fois par semaine sur chaque appareil, à partir de son propre téléchargement de vos courriels, pour chaque thème de 20 courriels de 3 expéditeurs ou plus ; deux appareils qui ont les mêmes courriels font la même table.
    58. Sioul : chaque adresse et ce que vous avez envoyé, le plus récent d’abord, chaque courriel une fois ([Toutes les adresses](#all-addresses)).
    59. Thunderbird : le mode Dossiers unifiés, où les boîtes de réception de tous les comptes viennent d’abord, puis les brouillons, les envoyés et la corbeille. Le mode par défaut est Tous les dossiers : il faut donc le choisir.
    60. Gmail : sur le web, relever un autre compte par POP n’accepte plus de nouveaux utilisateurs depuis le premier trimestre 2026, et cesse pour les autres en janvier 2027. « Toutes les boîtes de réception » est documenté pour ses applications pour téléphone.
    61. Outlook : sur un Mac, la boîte de réception sous Tous les comptes. Outlook sur Windows et sur le web n’ont pas été vérifiés.
    62. Apple Mail sur un Mac : la boîte Toutes les boîtes de réception, ajoutée aux Favoris.
    63. Proton Mail : les applications passent d’une boîte de compte à l’autre. Pour réunir des comptes dans une seule boîte, les autres sont fusionnés dans un compte payant et supprimés pour toujours.
    64. Thunderbird : une seule boîte de réception sur Android. L’application iOS n’avait pas de date de sortie dans le rapport de l’équipe de septembre 2025.
    65. Gmail : « Toutes les boîtes de réception » dans l’application, sur Android, iPhone et iPad.
    66. Outlook : une seule boîte de réception dans les applications pour Android et iOS.
    67. Apple Mail sur un iPhone : absent de la page d’Apple qui a pu être lue.

    Spark offre une seule boîte de réception pour tous les comptes, triée en courrier personnel, infolettres et notifications, les personnes en haut. Celle de Canary est facultative : une seule liste, ou un compte à la fois. K-9 Mail annonce une boîte unifiée, et son site désigne Thunderbird pour Android comme son avenir.

=== "Technique"

    | | Sioul | Thunderbird | FairEmail | Proton Mail | Gmail | Outlook |
    |---|---|---|---|---|---|---|
    | SPF, DKIM et DMARC vérifiés par l’application elle-même | ✓¹ | ✗² | en partie³ | —⁴ | —⁴ | —⁴ |
    | Le résultat de chaque vérification affiché sur le courriel | ✓ | ✗² | ✓⁵ | ✗⁶ | en partie⁷ | ✗⁸ |
    | Noms de domaine qui en imitent d’autres signalés | ✗⁹ | ✗ | ✗ | en partie¹⁰ | en partie¹¹ | en partie¹² |
    | OpenPGP intégré | ✓¹³ | ✓¹⁴ | en partie¹⁵ | ✓ | ✗¹⁶ | ✗ |
    | Autocrypt | ✓¹⁷ | en partie¹⁸ | en partie¹⁹ | ✗ | — | — |
    | Les clés des autres prises sur leur domaine (Web Key Directory) | ✓²⁰ | ✓²¹ | ✗²² | ✓²³ | — | — |
    | Votre clé OpenPGP sur une clé de sécurité | en partie²⁴ | en partie²⁵ | en partie²² | ✗²⁶ | — | — |
    | L’objet chiffré aussi | ✗²⁷ | ✓²⁸ | ✗ | ✗²⁹ | ✗³⁰ | ✗ |
    | S/MIME | ✗ | ✓ | ✓³¹ | ✗ | en partie³² | ✓³³ |
    | Comptes Google et Microsoft connectés sur leur propre page (OAuth) | en partie³⁴ | ✓ | ✓³⁵ | — | — | ✓ |
    | Aucun serveur de l’éditeur entre vous et votre fournisseur | ✓ | ✓³⁶ | ✓³⁷ | —³⁸ | —³⁸ | ✗³⁹ |
    | Logiciel libre | ✓⁴⁰ | ✓⁴¹ | ✓⁴² | en partie⁴³ | ✗⁴⁴ | ✗⁴⁵ |

    1. Sioul vérifie aussi ARC et le DNS inverse du serveur d’envoi, à l’arrivée de chaque courriel, par le DNS de votre système (`mail-auth`, de Stalwart).
    2. Thunderbird : seulement par une extension (DKIM Verifier).
    3. FairEmail affiche ce que votre serveur a noté ; il ne vérifie DKIM lui-même que par une option de débogage, et ajoute des vérifications de MX et de listes de blocage.
    4. Le fournisseur vérifie sur ses propres serveurs.
    5. FairEmail : un bouclier, et une bande colorée quand une vérification a échoué.
    6. Proton Mail : un avertissement seulement quand un courriel échoue.
    7. Gmail : « Envoyé par » et « Signé par » dans les détails du courriel ; l’en-tête complet sous **Afficher l’original**.
    8. Outlook : un « ? » quand l’expéditeur ne peut pas être vérifié.
    9. Sioul : prévu ; les noms empruntés avec des lettres qui se ressemblent sont vérifiés (l’autre onglet).
    10. Proton Mail avertit des lettres qui se ressemblent dans les liens.
    11. Gmail : une adresse qui imite celle d’un expéditeur connu est l’une des raisons d’un indésirable ; les domaines qui en imitent d’autres sont un réglage d’administrateur des comptes d’entreprise.
    12. Outlook : dans Defender pour Office 365, pour les entreprises.
    13. Sioul : Sequoia (RFC 9580), PGP/MIME (RFC 3156).
    14. Thunderbird : intégré depuis la version 78.
    15. FairEmail : par l’application OpenKeychain.
    16. Google dit que Gmail ne peut pas lire le contenu d’un courriel chiffré avec PGP.
    17. Sioul : envoyé avec chaque courriel dès que vous avez une clé ; lu seulement dans les courriels qui ne sont pas falsifiés.
    18. Thunderbird : envoyé quand votre clé est jointe, ou toujours si vous le choisissez ; les clés peuvent en être importées ; Autocrypt Gossip depuis la 115.7.
    19. FairEmail : envoyé avec les courriels signés ou chiffrés ; les clés qu’il lit vont à OpenKeychain.
    20. Sioul : quand vous appuyez sur **Chercher leurs clés**, puis keys.openpgp.org.
    21. Thunderbird : et keys.openpgp.org.
    22. FairEmail : laissé à OpenKeychain.
    23. Proton Mail : ses serveurs cherchent les clés.
    24. Sioul : une carte OpenPGP (YubiKey, Nitrokey), par le service de cartes à puce du système sur un ordinateur, tenue contre un téléphone ou une tablette (NFC) ou branchée dessus (USB-C) ; essayée avec une vraie clé, une YubiKey 5, sous Linux (8 octobre 2026), sur Android avec une carte de remplacement seulement.
    25. Thunderbird : par GnuPG, installé et réglé à part ; signer et déchiffrer seulement.
    26. Proton Mail : ses clés de sécurité servent à se connecter au compte.
    27. Sioul : prévu.
    28. Thunderbird : par défaut depuis la version 91 ; on peut le désactiver.
    29. Proton Mail : « l’objet des messages Proton Mail n’est pas chiffré de bout en bout ».
    30. Gmail : le chiffrement côté client laisse l’objet, les destinataires et les heures.
    31. FairEmail : signer et chiffrer sont des fonctions payantes.
    32. Gmail : S/MIME hébergé, avec certaines offres Workspace.
    33. Outlook : avec un certificat, en général fourni par votre organisation.
    34. Sioul : Google, avec une clé Google à vous ; Microsoft, avec l’application de Sioul ou la vôtre, pas encore essayé avec un vrai compte Microsoft.
    35. FairEmail : pas dans la version de F-Droid.
    36. Thunderbird : les courriels vont directement à votre fournisseur ; Mozilla apprend le domaine de votre adresse quand vous l’ajoutez, et reçoit de la télémétrie tant que vous ne la désactivez pas.
    37. FairEmail : une page de FairEmail peut relayer la connexion OAuth quand Android ne le peut pas.
    38. C’est votre fournisseur.
    39. Outlook : vos autres comptes peuvent être synchronisés par le cloud de Microsoft, qui garde une copie de leurs courriels (les applications pour téléphone, le nouvel Outlook pour Mac, et les comptes Gmail et Yahoo dans le nouvel Outlook pour Windows).
    40. Sioul : GPL-3.0-or-later.
    41. Thunderbird : MPL 2.0 ; Apache 2.0 sur Android.
    42. FairEmail : GPL-3.0-or-later, certaines fonctions payantes.
    43. Proton Mail : ses applications sont libres ; ses serveurs ne le sont pas.
    44. Gmail : Google concède ses logiciels pour un usage personnel, pas pour les transmettre.
    45. Outlook : Microsoft interdit de copier ou de distribuer ses logiciels.

??? info "Sources (en anglais)"
    Les articles d’aide de Mozilla ont été lus dans les copies de l’Internet Archive, support.mozilla.org refusant ce jour-là la lecture automatique.

    - Thunderbird, contenu distant dans les courriels : <https://support.mozilla.org/en-US/kb/remote-content-in-messages>, lu le 8 octobre 2026.
    - Thunderbird, courriels indésirables : <https://support.mozilla.org/en-US/kb/thunderbird-and-junk-spam-messages>, lu le 8 octobre 2026.
    - Thunderbird, détection des escroqueries : <https://support.mozilla.org/en-US/kb/thunderbirds-scam-detection>, lu le 8 octobre 2026.
    - Thunderbird, réglages de vie privée (antivirus) : <https://support.mozilla.org/en-US/kb/privacy-panel-settings-in-thunderbird>, lu le 8 octobre 2026.
    - Thunderbird, filtres : <https://support.mozilla.org/en-US/kb/organize-your-messages-using-filters>, lu le 8 octobre 2026.
    - Thunderbird, recherches enregistrées : <https://support.mozilla.org/en-US/kb/using-saved-searches>, lu le 8 octobre 2026.
    - Thunderbird, OpenPGP, mode d’emploi et questions (OpenPGP, Autocrypt, WKD, objets chiffrés) : <https://support.mozilla.org/en-US/kb/openpgp-thunderbird-howto-and-faq>, lu le 8 octobre 2026.
    - Thunderbird, cartes à puce : <https://wiki.mozilla.org/Thunderbird:OpenPGP:Smartcards>, lu le 8 octobre 2026.
    - Thunderbird, raccourcis clavier (Envoyer plus tard) : <https://support.mozilla.org/en-US/kb/keyboard-shortcuts-thunderbird>, lu le 8 octobre 2026.
    - Thunderbird, notes de version 115.0, 115.7.0, 142.0 et 145.0 : <https://www.thunderbird.net/en-US/thunderbird/releases/>, lu le 8 octobre 2026.
    - Thunderbird, avis de confidentialité : <https://www.mozilla.org/en-US/privacy/thunderbird/>, lu le 8 octobre 2026.
    - Thunderbird, à propos (licence) : <https://www.thunderbird.net/en-US/about/>, lu le 8 octobre 2026.
    - Thunderbird, extension DKIM Verifier : <https://addons.thunderbird.net/en-US/thunderbird/addon/dkim-verifier/>, lu le 8 octobre 2026.
    - Thunderbird pour Android, OpenPGP : <https://support.mozilla.org/en-US/kb/openpgp-thunderbird-android-howto>, lu le 8 octobre 2026.
    - Gmail, authentification : <https://support.google.com/mail/answer/180707>, lu le 8 octobre 2026.
    - Gmail, indésirables et raisons affichées : <https://support.google.com/mail/answer/1366858>, lu le 8 octobre 2026.
    - Gmail, « Ce message pourrait être une escroquerie » : <https://support.google.com/mail/answer/1074268>, lu le 8 octobre 2026.
    - Gmail, images : <https://support.google.com/mail/answer/145919>, lu le 8 octobre 2026.
    - Gmail, antivirus : <https://support.google.com/mail/answer/25760>, lu le 8 octobre 2026.
    - Gmail, filtres : <https://support.google.com/mail/answer/6579>, lu le 8 octobre 2026.
    - Gmail, recherche : <https://support.google.com/mail/answer/7190> et <https://support.google.com/mail/answer/6593>, lu le 8 octobre 2026.
    - Gmail, désabonnement : <https://support.google.com/mail/answer/15433283>, lu le 8 octobre 2026.
    - Gmail, annuler l’envoi : <https://support.google.com/mail/answer/2819488>, lu le 8 octobre 2026.
    - Gmail, envoi programmé : <https://support.google.com/mail/answer/9214606>, lu le 8 octobre 2026.
    - Gmail, rappel plus tard : <https://support.google.com/mail/answer/7622010>, lu le 8 octobre 2026.
    - Gmail, S/MIME : <https://support.google.com/mail/answer/6330403>, lu le 8 octobre 2026.
    - Gmail, chiffrement côté client : <https://support.google.com/mail/answer/13317990>, lu le 8 octobre 2026.
    - Gmail, PGP : <https://support.google.com/transparencyreport/answer/7381230>, lu le 8 octobre 2026.
    - Gmail, autres comptes : <https://support.google.com/mail/answer/16604719> et <https://support.google.com/mail/answer/17101213>, lu le 8 octobre 2026.
    - Google, conditions d’utilisation (licence des logiciels) : <https://policies.google.com/terms>, lu le 8 octobre 2026.
    - Outlook, hameçonnage et comportements suspects : <https://support.microsoft.com/en-us/outlook/mail/phishing-and-suspicious-behavior-in-outlook>, lu le 8 octobre 2026.
    - Outlook, politiques anti-hameçonnage de Defender pour Office 365 : <https://learn.microsoft.com/en-us/defender-office-365/anti-phishing-policies-about>, lu le 8 octobre 2026.
    - Outlook, protection des images externes dans Outlook.com : <https://support.microsoft.com/en-us/office/external-image-protection-in-outlook-com-43c0c17e-8fd1-41c6-93fe-ffe54638e82b>, lu le 8 octobre 2026.
    - Outlook, bloquer les images externes : <https://support.microsoft.com/en-us/outlook/what-is-block-external-images-in-my-settings>, lu le 8 octobre 2026.
    - Outlook, téléchargement des images dans Outlook classique : <https://support.microsoft.com/en-us/office/block-or-unblock-automatic-picture-downloads-in-email-messages-15e08854-6808-49b1-9a0a-50b81f2d617a>, lu le 8 octobre 2026.
    - Outlook, sécurité avancée d’Outlook.com (pièces jointes) : <https://support.microsoft.com/en-us/office/advanced-outlook-com-security-for-microsoft-365-subscribers-882d2243-eab9-4545-a58a-b36fee4a46e2>, lu le 8 octobre 2026.
    - Outlook, filtre des courriels indésirables : <https://support.microsoft.com/en-us/outlook/filter-junk-email-and-spam-in-outlook>, lu le 8 octobre 2026.
    - Outlook, règles : <https://support.microsoft.com/en-us/outlook/mail/manage-email-messages-by-using-rules-in-outlook>, lu le 8 octobre 2026.
    - Outlook, recherche : <https://support.microsoft.com/en-us/outlook/getstarted/how-to-search-in-outlook>, lu le 8 octobre 2026.
    - Outlook, abonnements : <https://support.microsoft.com/en-us/outlook/how-to-manage-email-subscriptions-in-outlook-com>, lu le 8 octobre 2026.
    - Outlook, annuler l’envoi : <https://support.microsoft.com/en-us/outlook/mail/how-to-recall-an-email-in-outlook-requirements-limitations-steps>, lu le 8 octobre 2026.
    - Outlook pour Mac, annuler l’envoi : <https://support.microsoft.com/en-us/outlook/undo-send-in-outlook-for-mac>, lu le 8 octobre 2026.
    - Outlook, envoi programmé : <https://support.microsoft.com/en-us/outlook/mail/delay-or-schedule-sending-email-messages-in-outlook>, lu le 8 octobre 2026.
    - Outlook, rappel plus tard : <https://support.microsoft.com/en-us/outlook/officeweb/organize-your-inbox>, lu le 8 octobre 2026.
    - Outlook, S/MIME : <https://support.microsoft.com/en-us/outlook/mail/set-up-outlook-to-use-s-mime-encryption>, lu le 8 octobre 2026.
    - Outlook, « Chiffrer » pour Personnel et Famille : <https://support.microsoft.com/en-us/outlook/send-encrypted-messages-with-a-microsoft-365-personal-or-family-subscription>, lu le 8 octobre 2026.
    - Outlook, ajouter des comptes : <https://support.microsoft.com/en-us/outlook/getstarted/add-an-email-account-to-outlook-for-windows>, lu le 8 octobre 2026.
    - Outlook, ajouter un compte Gmail : <https://support.microsoft.com/en-us/outlook/getstarted/add-a-gmail-account-to-outlook-for-windows>, lu le 8 octobre 2026.
    - Outlook, synchroniser d’autres comptes par le cloud de Microsoft : <https://support.microsoft.com/en-us/outlook/getstarted/sync-your-account-in-outlook-to-the-microsoft-cloud>, lu le 8 octobre 2026.
    - Contrat de services Microsoft (licence des logiciels) : <https://www.microsoft.com/en-us/servicesagreement>, lu le 8 octobre 2026.
    - Apple Mail, vérifications d’iCloud Mail : <https://support.apple.com/en-us/102322>, lu le 8 octobre 2026.
    - Apple Mail, protéger la confidentialité des courriels sur un Mac : <https://support.apple.com/guide/mail/protect-email-privacy-mlhlp1205/mac>, lu le 8 octobre 2026.
    - Apple, les relais de la Protection de la confidentialité dans Mail : <https://www.apple.com/legal/privacy/data/en/mail-privacy-protection/>, lu le 8 octobre 2026.
    - Apple, protection contre les logiciels malveillants dans macOS : <https://support.apple.com/guide/security/protecting-against-malware-sec469d47bd8/web>, lu le 8 octobre 2026.
    - Apple Mail, courriels indésirables sur un Mac : <https://support.apple.com/guide/mail/reduce-junk-mail-mlhlp1065/mac>, lu le 8 octobre 2026.
    - Apple, courriels indésirables dans iCloud : <https://support.apple.com/guide/icloud/manage-junk-mail-mm6b1a2ced/icloud>, lu le 8 octobre 2026.
    - Apple Mail, règles et boîtes aux lettres intelligentes sur un Mac : <https://support.apple.com/guide/mail/automatically-sort-incoming-emails-mlhlp1190/mac>, lu le 8 octobre 2026.
    - Apple, règles d’iCloud Mail sur un iPhone : <https://support.apple.com/guide/iphone/icloud-mail-rules-automatically-apply-iph02be4f1c8/ios>, lu le 8 octobre 2026.
    - Apple Mail, recherche : <https://support.apple.com/guide/iphone/search-for-email-iphb2eab8035/ios> et <https://support.apple.com/guide/mail/search-for-emails-mlhlp1003/mac>, lu le 8 octobre 2026.
    - Apple, nettoyage d’iCloud Mail : <https://support.apple.com/guide/iphone/automatically-clean-up-icloud-mail-iphb48813489/ios>, lu le 8 octobre 2026.
    - Apple Mail, annuler l’envoi : <https://support.apple.com/guide/iphone/unsend-email-with-undo-send-iph0e7288015/ios>, lu le 8 octobre 2026.
    - Apple Mail, envoyer plus tard : <https://support.apple.com/guide/iphone/send-email-iph742b6abb1/ios>, lu le 8 octobre 2026.
    - Apple Mail, rappel plus tard : <https://support.apple.com/guide/iphone/check-your-email-iph461684497/ios>, lu le 8 octobre 2026.
    - Apple, S/MIME sur les appareils gérés : <https://support.apple.com/guide/deployment/mail-payload-settings-dep9c14bfc5/web>, lu le 8 octobre 2026.
    - Apple, comptes de courriel sur un iPhone : <https://support.apple.com/guide/iphone/set-up-mail-contacts-and-calendar-accounts-ipha0d932e96/ios>, lu le 8 octobre 2026.
    - Proton Mail, avertissement d’échec d’authentification : <https://proton.me/support/email-has-failed-its-domains-authentication-requirements-warning>, lu le 8 octobre 2026.
    - Proton Mail, fonctions de sécurité (PhishGuard) : <https://proton.me/mail/security>, lu le 8 octobre 2026.
    - Proton Mail, liens homographes : <https://proton.me/support/homograph-attacks>, lu le 8 octobre 2026.
    - Proton Mail, protection contre les traqueurs : <https://proton.me/support/email-tracker-protection>, lu le 8 octobre 2026.
    - Proton Mail, images : <https://proton.me/support/protonmail-images>, lu le 8 octobre 2026.
    - Proton Mail, politique de confidentialité (analyse antivirus) : <https://proton.me/mail/privacy-policy>, lu le 8 octobre 2026.
    - Proton Mail, filtrage des indésirables : <https://proton.me/support/spam-filtering>, lu le 8 octobre 2026.
    - Proton Mail, filtres : <https://proton.me/support/email-inbox-filters>, lu le 8 octobre 2026.
    - Proton Mail, filtres Sieve : <https://proton.me/support/sieve-advanced-custom-filters>, lu le 8 octobre 2026.
    - Proton Mail, recherche : <https://proton.me/support/search> et <https://proton.me/support/search-message-content>, lu le 8 octobre 2026.
    - Proton Mail, désabonnement : <https://proton.me/support/auto-unsubscribe>, lu le 8 octobre 2026.
    - Proton Mail, annuler l’envoi : <https://proton.me/support/undo-send>, lu le 8 octobre 2026.
    - Proton Mail, envoi programmé : <https://proton.me/support/schedule-email-send>, lu le 8 octobre 2026.
    - Proton Mail, rappel plus tard : <https://proton.me/support/snooze-emails>, lu le 8 octobre 2026.
    - Proton Mail, chiffrement et objets : <https://proton.me/support/proton-mail-encryption-explained>, lu le 8 octobre 2026.
    - Proton Mail, PGP avec les autres : <https://proton.me/support/how-to-use-pgp>, lu le 8 octobre 2026.
    - Proton Mail, WKD : <https://proton.me/blog/security-updates-2019>, lu le 8 octobre 2026.
    - Proton Mail, courriels protégés par un mot de passe : <https://proton.me/support/password-protected-emails>, lu le 8 octobre 2026.
    - Proton, clés de sécurité : <https://proton.me/support/2fa-security-key>, lu le 8 octobre 2026.
    - Proton Mail, relier Gmail : <https://proton.me/blog/proton-mail-connect-gmail>, lu le 8 octobre 2026.
    - Proton, code ouvert : <https://proton.me/community/open-source>, lu le 8 octobre 2026.
    - Proton Mail, applications : <https://proton.me/mail/download>, lu le 8 octobre 2026.
    - FairEmail, FAQ (sections 12, 92, 111, 163 et 181), README, PRIVACY et CHANGELOG : <https://github.com/M66B/FairEmail>, lu le 8 octobre 2026.
    - Thunderbird, modes de dossiers (documentation de ses développeurs) : <https://source-docs.thunderbird.net/en/latest/frontend/mail_display.html>, lu le 6 novembre 2026.
    - Thunderbird sur un téléphone : <https://www.thunderbird.net/en-US/mobile/>, lu le 6 novembre 2026.
    - Thunderbird, rapport d’avancement mobile de septembre 2025 : <https://blog.thunderbird.net/2025/09/mobile-progress-report-july-august-2025/>, lu le 6 novembre 2026.
    - K-9 Mail : <https://k9mail.app/>, lu le 6 novembre 2026.
    - Gmail, tout votre courrier au même endroit dans l’application : <https://support.google.com/mail/answer/6078445?hl=en&co=GENIE.Platform%3DAndroid>, lu le 6 novembre 2026.
    - Gmail, la fin de la relève d’autres comptes par POP : <https://support.google.com/mail/answer/16604719?hl=en>, lu le 6 novembre 2026.
    - Outlook pour Mac, la boîte unifiée : <https://support.microsoft.com/en-US/Outlook/unified-inbox-in-outlook-for-mac>, lu le 6 novembre 2026.
    - Outlook pour Android et iOS, la boîte unifiée (édition tchèque) : <https://support.microsoft.com/cs-cz/outlook/how-do-i-consolidate-unify-my-email-accounts-in-my-inbox>, lu le 6 novembre 2026.
    - Apple Mail sur un Mac, Toutes les boîtes : <https://support.apple.com/guide/mail/switch-to-mail-mlhle2e8ce37/mac>, lu le 6 novembre 2026.
    - Apple Mail sur un iPhone, ses catégories : <https://support.apple.com/en-us/104971>, lu le 6 novembre 2026.
    - Proton Mail, fusionner des comptes : <https://proton.me/support/combine-accounts>, lu le 6 novembre 2026.
    - Proton Mail, plusieurs comptes sur Android (2019) : <https://proton.me/blog/android-multi-account-support>, lu le 6 novembre 2026.
    - Spark, sa boîte intelligente : <https://sparkmailapp.com/features/smart_inbox>, lu le 6 novembre 2026.
    - Canary Mail, son blogue sur plusieurs comptes : <https://canarymail.io/blog/best-email-app-multiple-accounts>, lu le 6 novembre 2026.

## Côté technique {#for-technical-readers}

### Les adresses qui fonctionnent {#which-addresses-work}

Tout serveur IMAP et SMTP qui accepte un mot de passe par une connexion chiffrée : TLS dès le premier octet (ports 993 et 465, comme le préfère la RFC 8314) ou STARTTLS (143 et 587), jamais une connexion en clair ; un serveur qui ne propose pas STARTTLS est refusé. Les certificats sont vérifiés avec ceux de votre système (rustls, TLS 1.2 et 1.3). IMAP4rev2 (RFC 9051) et IMAP4rev1, avec IDLE (RFC 2177, renouvelé toutes les cinq minutes), MOVE, UIDPLUS et SPECIAL-USE ; chaque adresse est gardée en Maildir, dont vous seul pouvez lire les fichiers sous Linux et macOS.

Gmail accepte un mot de passe d’application, ou **Se connecter avec Google** avec une clé Google à vous (OAuth 2.0 pour les applications natives, PKCE, SASL XOAUTH2) ; pour une adresse Google Workspace, cette connexion est la façon fiable, car Google peut ne pas proposer de mots de passe d’application aux comptes d’une organisation et, depuis le 1er mai 2025, ne laisse plus d’autres applications se connecter à Workspace avec un nom d’utilisateur et un mot de passe, appareils de bureau à part. Les mots de passe d’application demandent la validation en deux étapes, peuvent manquer avec des clés de sécurité pour seule seconde étape ou avec la Protection Avancée, et un changement de mot de passe les révoque tous. Pas encore essayé avec Google lui-même ([Gmail et Google Workspace](first-steps.md#gmail-and-google-workspace)). Yahoo Mail (yahoo.com et ses domaines par pays, ymail.com, myyahoo.com, rocketmail.com) accepte un mot de passe d’application, créé sur la page de sécurité du compte Yahoo, et jamais le mot de passe du compte : Sioul n’a pas de connexion sur la page de Yahoo. Ses serveurs viennent de la liste des fournisseurs de Thunderbird (`imap.mail.yahoo.com`, port 993, et `smtp.mail.yahoo.com`, port 465, tous deux chiffrés dès le premier octet) ; le formulaire dit où créer le mot de passe d’application avant qu’un mot de passe ne soit tapé, et un mot de passe que Yahoo refuse, à la réception ou à l’envoi, reçoit pour réponse la même page. Essayé avec un vrai compte Yahoo ; quand Yahoo ne propose aucun mot de passe d’application à un compte, Sioul ne peut pas s’y connecter ([Yahoo Mail](first-steps.md#yahoo-mail)). Les adresses Outlook.com, Hotmail, Live, MSN et Microsoft 365 se connectent sur la page de Microsoft de la même façon, sans aucun secret (Sioul est un client public), pas encore essayé contre Microsoft lui-même ([Outlook.com, Hotmail et Microsoft 365](first-steps.md#outlook-and-microsoft-365)). Une adresse à un domaine à vous gardé chez un hébergeur se trouve par l’entrée de l’hébergeur dans la liste de Thunderbird, interrogée d’après les noms des serveurs qui reçoivent les courriels du domaine, ou par les enregistrements SRV du domaine (RFC 6186, RFC 8314), chacun dit comme à vérifier ; un nom qui n’est qu’un alias du serveur de l’hébergeur, dont le certificat nomme l’hébergeur, n’est jamais proposé, et un refus pour un tel certificat le dit ([Votre propre domaine chez un hébergeur](first-steps.md#your-own-domain-at-a-host)). JMAP, POP3 et les protocoles propres à Exchange ne sont pas pris en charge. Plus de détails dans [Fonctionne avec](compatibility.md#mail).

### Comment un expéditeur est vérifié {#how-a-sender-is-checked}

Quand un courriel est relevé, Sioul le vérifie lui-même, par le DNS de votre système (`mail-auth`, de Stalwart), en vingt secondes au plus :

- **SPF** (RFC 7208), sur le serveur qui a remis le courriel à votre fournisseur : la première adresse publique en partant du haut des lignes `Received`, puisque chaque ligne en dessous pourrait être écrite par n’importe qui ;
- **DKIM** (RFC 6376), chaque signature contre la clé que publie son domaine, à l’arrivée, puisque les clés changent et que certaines signatures expirent en quelques jours ;
- **DMARC** (RFC 7489), avec la politique du domaine lui-même ;
- **ARC** (RFC 8617), pour les courriels transférés, et le **DNS inverse** du serveur d’envoi.

Les résultats sont écrits en tête du courriel gardé, dans un en-tête `Authentication-Results` (RFC 8601), sous un nom que seule votre copie de Sioul utilise, terminé par `.invalid`, pour qu’aucun expéditeur ne puisse écrire des résultats qui passeraient pour ceux de Sioul. Sioul se fie d’abord à eux, puis à l’en-tête de votre fournisseur, dont il apprend le nom dans vos courriels. Un courriel trop gros pour être relevé en entier est vérifié sur ses en-têtes : DKIM et ARC ne sont alors pas dits, et DMARC ne l’est que s’il passe.

- **Vérifié** : DMARC passe pour le domaine affiché dans De, ou une signature DKIM valide de ce même domaine. La signature d’un autre domaine ne prouve rien de l’expéditeur.
- **Falsifié** : DMARC échoue, et le domaine demande aux destinataires d’en tenir compte (`p=quarantine` ou `p=reject`). Avec `p=none`, ou par une liste de diffusion, qui réécrit ce qu’elle relaie, l’expéditeur est seulement non vérifié ; une liste ne compte que si quelqu’un en répond : un sceau de votre fournisseur ou d’un de vos propres domaines, posé en chemin avant que votre fournisseur ne le reçoive (son propre sceau à l’arrivée ne répond de rien), ou la signature de la liste elle-même, puisque n’importe qui peut écrire des en-têtes de liste. La ligne de raison dit qui en a répondu : « lists.example.org l’a signé ». Aucune liste ne relaie vos codes : un code qui échoue à DMARC sous une politique est falsifié, en-têtes de liste ou non.
- **Non authentifié** : SPF et DKIM ont tous deux échoué, et ni DMARC ni une chaîne ARC scellée par votre fournisseur ou l’un de vos domaines ne s’en porte garant. Rien ne prouve qu’il vient de l’adresse qu’il affiche : son expéditeur compte comme un inconnu pour chaque règle du Porche (filtre d’accueil, jugement des filtres à indésirables, aucune file de projet par l’adresse).

Survoler le bouclier montre chaque vérification, son résultat, le domaine concerné, et qui l’a faite : Sioul à l’arrivée, ou votre fournisseur. L’avis de votre fournisseur sur les indésirables (les en-têtes de SpamAssassin ou de rspamd) n’est lu que dans les lignes qu’il a écrites lui-même, au-dessus de celle où le courriel est entré.

**La marque de votre fournisseur dans l’objet** : le filtre d’un fournisseur qui écrit sa marque au début de l’objet (« \*\*\*SPAM\*\*\* », « [SPAM] ») casse la signature de l’expéditeur. Quand un filtre de votre fournisseur a marqué un courriel et que sa signature échoue, Sioul ôte la marque, trouvée par sa forme (entre étoiles, crochets, accolades ou parenthèses, ou un mot suivi de deux-points), et vérifie de nouveau : si la signature tient alors, l’expéditeur est vérifié, DMARC est jugé de nouveau à partir d’elle, et vous voyez l’objet tel que l’expéditeur l’a écrit, avec une marque discrète, « Votre fournisseur l’a marqué comme indésirable. » Sinon la vérification échoue, comme il se doit. Quand votre fournisseur joint l’original à son propre rapport, Sioul vérifie l’original. Les courriels gardés avant cela ont été vérifiés de nouveau une fois, en arrière-plan.

### Les noms empruntés {#borrowed-names}

Une signature prouve un domaine, pas le nom écrit devant l’adresse. Sioul compare le nom affiché avec une cinquantaine de marques et de services publics, français pour la plupart (les impôts, l’assurance maladie, la CAF, l’ANTAI, France Travail, La Poste et les transporteurs de colis, les fournisseurs d’énergie, les opérateurs de téléphone, les banques) à côté de grandes plateformes (Amazon, PayPal, Netflix, Apple, Google, Microsoft), et avec vos propres domaines, après avoir réduit les deux à un squelette de lettres qui se ressemblent (la détection des confusables d’Unicode, UTS #39 : l pour I, 0 pour O, rn pour m, les lettres cyrilliques). Un nom qui en revendique un depuis une adresse hors de ses domaines est une usurpation ([Le Porche](porch.md#forged-mail)) ; un expéditeur que vous connaissez, ou que vous avez laissé entrer, garde le nom qu’il utilise. Les mots du nom comptent aussi écrits ensemble (« ServiceExemple »), de même qu’un domaine écrit dans le nom, l’étiquette au début de l’objet (« [Exemple] … »), le nom de votre hébergeur de courriel, et une de vos propres adresses prise comme nom. Les grands fournisseurs partagés, comme gmail.com, ne sont le domaine de personne. Les noms de domaine qui en imitent d’autres ne sont pas encore vérifiés.

### Les courriels affichés sans risque {#mail-shown-safely}

Le HTML est nettoyé avec une liste de ce qui est permis (`ammonia`) : la structure du texte et les liens seulement ; les styles, les scripts et l’en-tête de la page retirés avec leur contenu, les commentaires aussi ; aucun attribut sauf l’adresse d’un lien et ceux d’une image (plus bas) ; seulement les liens `http`, `https` et `mailto` ; les liens relatifs refusés, puisqu’ils nommeraient un fichier ou un partage de votre ordinateur. Les images (`img`) ne gardent que leur adresse, leur taille et leur description : celles du courriel lui-même (`cid:`) et celles écrites dedans (`data:image/…`) s’affichent tout de suite, lues dans le courriel, 8 Mo au plus chacune et seulement quand leurs octets sont une image PNG, JPEG, GIF ou WebP ; celles du réseau (`http`, `https`) ne sont chargées que quand vous le demandez ou que votre réglage le dit, en HTTPS seulement (une adresse `http` est demandée en `https`), sur le web public seulement (jamais une adresse écrite en chiffres, un nom de votre réseau comme `imprimante.local`, une adresse qui porte un utilisateur ou un mot de passe, ni un nom qui mène à un appareil de votre réseau, vérifié à chaque redirection), 48 au plus par courriel et 32 Mo en tout, sans cookie ni référent, puis affichées depuis la mémoire comme images `data:` ; rien d’autre n’est jamais chargé. Une image marquée large ou haute d’un ou deux pixels, ou cachée par son style (`display:none`, `visibility:hidden`, `opacity:0`), est une image de pistage, laissée de côté et jamais chargée ; celle qu’un élément autour d’elle cache, ou qui ne dit pas sa taille, ne se reconnaît qu’une fois chargée, et n’est alors pas affichée. Le site d’un lien est lu après tout `nom@` placé devant pour tromper (`https://banque.example@autre.example` affiche autre.example), et un lien `mailto:` ouvre un brouillon vers sa seule adresse, sans l’objet ni le texte qu’il remplirait.

### L’antivirus {#the-antivirus}

Sous Windows, Sioul demande à l’antivirus que Windows fait tourner (Microsoft Defender par défaut, ou celui qui est installé) par chaque porte que Windows a, la plus récente d’abord : l’Antimalware Scan Interface (AMSI, Windows 10 et 11), qui donne un verdict, puis le service des pièces jointes de Windows, qu’utilisent les logiciels de courriel, qui peut passer le fichier à l’antivirus mais ne donne pas de verdict : un fichier qu’il refuse, supprime ou modifie est refusé, celui qu’il laisse passer est dit non vérifié, jamais sain. Quel antivirus est là, et son nom, c’est ce que dit le Centre de sécurité Windows ; quand il ne peut pas le dire, Sioul dit qu’il ne sait pas et demande quand même. Aucune des deux portes n’est nécessaire pour que Sioul démarre. Cela suit la documentation de Microsoft et est construit par les compilations automatiques du projet, mais n’a pas encore tourné sur un ordinateur Windows. Sous Linux et macOS, ClamAV quand le système l’a : son démon (`clamdscan --fdpass`), sinon son analyseur avec les signatures du système, sinon avec des signatures que Sioul tient à jour une fois par jour avec le `freshclam` du système. Rien de ClamAV n’est fourni avec Sioul. Un Flatpak ne peut pas joindre le ClamAV du système, et demande. Les programmes (`.exe`, `.js`, `.lnk`, `.desktop`, `.iso`…) ne sont jamais qu’enregistrés. Le nom d’une pièce jointe est nettoyé avant d’être écrit : aucun dossier dedans, et sous Windows aucun nom de périphérique ni flux caché. Les fichiers ouverts ou enregistrés portent la Mark of the Web de Windows (`Zone.Identifier`, zone 3) ou l’attribut de quarantaine de macOS (`com.apple.quarantine`). Sur Android, rien n’est analysé : Android n’offre aucun moyen de faire analyser un fichier par une autre application, et ClamAV n’y tourne pas. La pièce jointe va à l’application que vous choisissez par une adresse `content://` prêtée en lecture seule, pour ce seul fichier ; son type vient de son nom, jamais du courriel, et n’est jamais celui de l’installateur d’Android.

### OpenPGP {#openpgp}

Sioul utilise Sequoia (OpenPGP, RFC 9580) avec sa cryptographie en pur Rust et sa politique standard, la même sur chaque système. Les courriels partent en PGP/MIME (RFC 3156) : signés seuls en `multipart/signed`, sinon en `multipart/encrypted` avec la signature à l’intérieur, chiffrés pour chaque destinataire et pour vous, pour que vous puissiez les relire dans Envoyés. Le PGP en ligne est lu aussi. Un courriel déchiffré ne vit qu’en mémoire. Une clé créée dans Sioul est en Curve25519 (EdDSA pour signer, ECDH pour chiffrer), valable trois ans, sa phrase de passe tirée au hasard et gardée dans votre trousseau. Son certificat de révocation, qui déclare la clé hors d’usage si elle est un jour perdue ou volée, est gardé à côté d’elle, dans `pgp/own/` du dossier de données de Sioul (`~/.local/share/sioul/` sous Linux), lisible par vous seulement ; **Enregistrer le certificat de révocation**, à côté de la clé dans Comptes, en met une copie dans vos téléchargements, à garder en lieu sûr, ailleurs que sur votre appareil. Qui le détient peut révoquer votre clé. Sioul ne sait pas encore révoquer une clé : le certificat attend ce jour-là. Les clés des autres viennent de leurs courriels (Autocrypt, jamais d’un courriel falsifié, pour qu’un courriel falsifié ne puisse pas glisser une clé pour quelqu’un à qui vous écrivez), d’un fichier, ou, quand vous le demandez, du Web Key Directory de leur domaine, puis de keys.openpgp.org, en HTTPS. Vos propres clés restent sur l’appareil où elles ont été créées ou importées ; les clés publiques des autres voyagent vers vos autres appareils, scellées. Pas encore : les en-têtes protégés (l’objet reste lisible), révoquer ou prolonger une clé, S/MIME.

### Les clés de sécurité {#security-keys}

Une carte OpenPGP (spécification 3.4 : une YubiKey, une Nitrokey), jointe par le service de cartes à puce du système (PC/SC : pcscd sous Linux, le service Carte à puce sous Windows, CryptoTokenKit sous macOS). La carte signe une empreinte ou ouvre une clé de session elle-même ; ses clés privées ne la quittent jamais, et chaque signature qu’elle fait est vérifiée avec votre certificat avant usage. Le code PIN est tapé dans Sioul, gardé chiffré en mémoire, oublié quinze minutes après son dernier usage, quand la clé est retirée ou que Sioul se ferme, et jamais écrit ni journalisé : Sioul n’installe aucun journal, et plafonne la journalisation dès son démarrage, puisque les traces de la bibliothèque de la carte contiendraient le code PIN. La carte est remise à zéro après chaque opération, pour qu’aucun autre programme ne la trouve déverrouillée. Sioul ne demande jamais le code PIN d’administration et ne crée ni ne charge jamais de clés sur la carte. Essayé avec une carte logicielle, et avec une vraie YubiKey 5 sous Linux le 8 octobre 2026 : mise en place, renouvelée par GnuPG, signature et chiffrement à l’envoi, ouverture de courriels chiffrés ; pas encore avec une vraie clé sous Windows ni macOS. Sur Android, la même carte, tenue contre lui (NFC, IsoDep d’Android) ou branchée sur son port USB-C (CCID par l’API hôte USB d’Android, sa seule interface carte à puce) : le code PIN d’abord, tapé à chaque usage et jamais gardé, puis une seule visite qui lit la clé, la vérifie, lui donne le code PIN, signe ou ouvre, et la verrouille de nouveau (VERIFY de remise à zéro, carte OpenPGP 3.4.1 §7.2.2) ; testé avec une carte de remplacement, pas encore avec une vraie clé. Une clé à qui il ne reste qu’un essai de code PIN ne reçoit le code PIN qu’une fois que vous l’avez retapé, prévenu. La limite : Sioul ne donne le code PIN qu’à une clé qui montre l’identité et les empreintes de la vôtre, mais elles sont publiques : une fausse carte faite pour les copier, à portée du téléphone ou branchée, recevrait le code PIN (jamais une clé privée).

### Le filtre à indésirables {#the-spam-filter}

Un classifieur fastText, entraîné sur chacun de vos appareils à partir de vos propres courriels : les mots, et des faits tirés des en-têtes, dont les résultats SPF, DKIM, DMARC, ARC et DNS inverse de Sioul lui-même. Il est calibré (Platt), puis réduit en une petite table de mots sous forme d’empreintes, sans aucun mot en clair, qui reste sur l’appareil qui l’a faite. Une nouvelle table ne remplace celle en service que si elle ne prend pas plus de bons courriels pour indésirables sur vos courriels les plus récents. Son apprentissage lit vos courriels sans rien changer sur le serveur, et garde ce qu’il a lu sur cet appareil. Plus de détails : [Vie privée et sécurité](privacy-security.md#your-own-spam-filter) et [les notes des développeurs (en anglais)](https://sioul.aurelienpierre.com/dev/spam-filter.html).

### Se désabonner en un clic {#unsubscribing-in-one-click}

Le « en un clic » (RFC 8058) ne sert que si une signature DKIM valide couvre à la fois `List-Unsubscribe` et `List-Unsubscribe-Post`, et appartient au domaine de De ou à celui de l’adresse elle-même ; il envoie le seul formulaire en HTTPS, vers un nom sur Internet, sans cookie ni rien de vous, ne suit les redirections qu’au sein du même site, et abandonne au bout de quinze secondes. Sinon, Sioul envoie le courriel que la liste demande (RFC 2369), depuis votre adresse, ou ouvre la page de la liste. Deux en-têtes `List-Unsubscribe`, ou une adresse inutilisable, et il ne fait rien.

Quitter les listes des courriels que vous dites indésirables n’utilise que ce clic, jamais le courriel ni la page, et ne l’envoie que si le journal des étiquettes de chaque appareil donne Indésirable comme votre dernier mot sur le courriel, si chaque copie ici obtient le clic d’un expéditeur en `Trust::Verified`, et si la liste n’est ni déjà quittée ni porteuse d’un courriel que vous avez dit pas indésirable. Un seul POST part vers chaque liste, à l’adresse de son plus récent courriel retenu ; seule une réponse 2xx inscrit la liste comme quittée.

### La recherche et les filtres sur le serveur {#search-and-filters-on-the-server}

Une recherche interroge les serveurs avec `UID SEARCH` pour les dossiers et les jours que cet appareil n’a pas, vérifie ici ce qu’ils trouvent sur ses en-têtes, et ne marque jamais rien comme lu (`BODY.PEEK`). Chez Gmail, les pièces jointes sont trouvées avec la recherche propre à Gmail. Avant qu’un filtre agisse, l’appareil marque le courriel du mot-clé `$SioulFiltered`, avec CONDSTORE (RFC 7162) quand le serveur le propose, pour que deux de vos appareils n’agissent jamais sur le même courriel. Les serveurs sans mots-clés (Exchange, Outlook.com) ne peuvent pas porter la marque ; là, ce qu’un filtre fait deux fois laisse le courriel comme une fois.

### Ce que Sioul écrit, et ce qu’il envoie {#what-sioul-writes-and-what-it-sends}

Relever ne change rien sur le serveur (`EXAMINE`, `BODY.PEEK`). Sioul n’y écrit que quand vous agissez, ou quand vos filtres et votre filtre à indésirables font ce que vous leur avez demandé : une marque de lecture quand vous ouvrez un courriel sur un appareil fait pour son adresse, un déplacement dix secondes après votre demande, une copie dans Envoyés, un mot-clé (`$Junk`, `$NotJunk`, `$SioulFiltered`, et `$SioulReplied` juste avant qu’une réponse automatique parte). Quand il envoie, il se présente comme `[127.0.0.1]`, pour que le nom de votre appareil n’entre pas dans les lignes `Received` du courriel ; il n’écrit pas de `X-Mailer`, et crée le Message-ID sous le domaine de votre propre adresse. Il n’envoie jamais d’accusé de lecture.
