
# Les stocks {#supplies}

## En bref {#in-short}

**Stocks** garde ce que vous utilisez ou vendez : timbres, enveloppes, cartes imprimées à la main, nourriture du chat. Chaque article dit combien il en reste, compté à partir de ce qui est arrivé et de ce que vos tâches ont utilisé. Une tâche peut dire ce qu’elle utilisera (« 1 timbre, 1 enveloppe, 1 carte ») ; la cocher faite le retire du stock, sans question, et une pression le change quand une deuxième enveloppe y est passée. Quand ce qui reste baisse, une tâche pour réapprovisionner est créée, une fois, dans la liste que vous choisissez. Rien ne devient rouge, rien ne compte ce qui est bas.

## Protégé par défaut {#what-is-protected}

- Vos stocks sont un fichier lisible sur votre appareil, parmi les propres listes de Sioul, et ce qui est arrivé et parti, un fichier par appareil à côté (tant que vous n’avez pas déplacé les listes de Sioul, les deux sont dans votre dossier de notes : [Où Sioul garde ses listes](sharing.md#where-sioul-keeps-its-lists)). Il n’y a pas de serveur de Sioul.
- Entre vos appareils, ils voyagent scellés par le partage de Sioul, dans **Projets et argent** : le dossier et son serveur voient que quelque chose a changé, jamais quoi ([Le partage](sharing.md)). Chaque appareil n’écrit que son propre fichier de mouvements : deux appareils n’écrivent jamais l’un par-dessus l’autre.
- Ce qu’une tâche prévoit d’utiliser et ce qu’elle a utilisé sont écrits dans la tâche elle-même, et voyagent donc avec elle jusqu’à votre serveur d’agendas : les autres programmes gardent ces lignes, Google Tasks non.
- Les tâches pour réapprovisionner vont dans la liste que vous choisissez : si cette liste est sur votre serveur d’agendas, leurs titres (« Réapprovisionner : timbres ») y sont aussi.

## La page {#the-page}

**Stocks** est parmi les lieux, après Projets.

- **Pour maintenant**, d’abord : les articles de ce à quoi sert ce moment (le travail aux heures de travail, vos démarches à leurs heures, les loisirs le reste du temps : [Les heures](hours.md)), par catégorie, une ligne chacun : son nom, combien il en reste une fois que les tâches ouvertes ont ce qu’elles prévoient (« reste 9 »), « prévu : 4 » quand il y en a, et un discret « stock bas » ou « épuisé ». Combien sont gardés pour d’autres moments tient en une ligne dessous.
- **Tous les articles**, à un onglet : chaque article quelle que soit l’heure, avec ce qui est en stock, son seuil et ses prix ; les archivés repliés à la fin.
- **Inventaire**, le troisième onglet : les mêmes articles en tableau, chaque champ une case que vous changez sur place. **Compté** montre en pâle ce que Sioul attend ; tapez un nombre pour compter, ou laissez-la pour ne rien écrire. **Entrée** écrit la ligne et descend dans la colonne où vous l’avez commencée : compter une étagère, c’est un nombre et Entrée à chaque fois. La dernière ligne crée un nouvel article, son compte en est le premier. **Colonnes** choisit les champs montrés, les vôtres parmi eux, et cet appareil garde ce choix. Chaque ligne écrite se reprend avec **Annuler**. Sur un téléphone, les cases sont empilées deux par deux.
- **⚙** : **Les tâches pour réapprovisionner vont dans** : une liste de tâches, sinon là où vont les démarches de Santé ; **Comparer les prix avec** : l’adresse qu’ouvre **Comparer les prix** ; **Icônes et couleurs des catégories** : chaque catégorie utilisée, avec **Icône et couleur…**. L’icône d’une catégorie se voit avant son nom, en tête de son groupe, et sa couleur si vous lui en avez donné une.
- **Lire un code** : un article trouvé ou fait d’après son code-barres ([Les codes](#codes)).

## Un article {#a-supply}

Un article est un **produit**, ce qui est pareil pour chacune de ses boîtes, et ses **lots**, chaque lot ou boîte arrivé, avec son propre compte et ses dates.

Un appui sur un article, sur la page, dans l’inventaire ou partout où il est lié, ouvre sa fiche, à côté de la page sur un ordinateur. **Nouveau** ▸ **Un article** en ouvre un nouveau là où vous êtes : tapez son nom, et **Entrée** le crée avec ce que sa fiche porte. Ses champs sont les pastilles et les lignes de la fiche, chacun enregistré dès que vous le changez :

- **Nom** : « Timbres », « Cartes cadeaux ».
- **Catégorie** : un mot à vous (« Poste », « Boutique ») ; celles en usage sont proposées.
- **À quoi il sert** : le travail, vos démarches, les loisirs, comme pour une tâche ; rien de coché, il se montre à toute heure.
- **Combien il y en a maintenant** : le premier compte d’un nouvel article, son premier lot ; **À consommer avant le** et **Lot** d’un code avec lui, quand le code les contient.
- **Seuil** : en dessous de combien il est bas, de ce qui reste une fois que les tâches prévues ont le leur ; vide, jamais bas.
- Sous **+ Détail** : le **conditionnement** (« boîte de 10 », « 500 g »), l’**unité** (rien pour une pièce, « g », « m », « feuilles »), l’**EAN ou UPC** (les chiffres sous son code-barres : [Codes](#codes)), le **prix d’achat** hors TVA et TVA comprise et le **prix de revente**, comme vous les écrivez ; **Acheté d’habitude par** (combien arrivent par commande : ce qu’apporte une tâche pour réapprovisionner une fois faite) ; la **référence du fournisseur** ; **votre propre code** (SKU) ; un **lien** (la page du fournisseur) ; **Ses tâches pour réapprovisionner vont dans le projet** ; et **vos propres champs**. La **note** est en dessous.

Sous ses champs, la fiche montre ce que l’article contient :

- **En stock** : le total du produit, avec **Reçu…** (tant sont arrivés : un nouveau lot, avec sa date limite et son numéro de lot quand vous les connaissez) et **Recompter…** (il y en a tant maintenant). Recompter est la façon de remettre un nombre juste, à tout moment ; rien ne vous demande jamais d’en vérifier un. Un stock sous zéro est montré tel quel, avec ce mot. La date limite la plus proche se lit sur la ligne de la page : « reste 9 · à consommer avant le 31 janvier ».
- **Lots** : chaque lot ou boîte arrivé, celui qui expire le premier en haut : combien il en reste dedans, quand il est arrivé, sa date limite, son numéro de lot. **Détails** ouvre son jour d’arrivée, sa date limite, son lot, sa commande (un numéro ou une page), le courriel de la commande (**Choisir un courriel…** parmi les vôtres) et **Compter** pour ce lot seul. Ce qu’une tâche utilise est pris dans le lot qui expire le premier. Les épuisés sont repliés sous la liste.
- **Prévu**, quand une tâche le prévoit : les tâches ouvertes qui l’utiliseront, chacune ouvrant sa tâche.
- **Historique** : ce qui est arrivé et parti, le plus récent d’abord, chacun disant pourquoi et ce qui restait après (« Utilisé : 1 → 11 », avec sa tâche) ; **Tout l’historique** montre au-delà des dix derniers.
- À son pied : **Le chercher** et **Comparer les prix**, une fois qu’il a un EAN ([plus bas](#look-it-up)) ; **Archiver** : un article qui a un historique n’est jamais supprimé ; archivé, il quitte les listes, et **Le reprendre** le ramène ; **Ajouter un champ à tous les articles…** donne à chaque article un champ à vous (une ligne, un texte, un nombre, un montant, un jour, un choix, oui ou non), comme les fiches des clients ont les leurs, et liste ceux qui existent avec leur ✕ : retiré, un champ se cache ; ce qui y était écrit reste.

  [![La fiche d’un article à la largeur d’un téléphone, sous Stocks et sa flèche de retour : l’icône de son type au-dessus de son titre, Pâtée pour chat, poulet ; ses champs en pastilles, Maison, À quoi il sert (encore vide), Seuil 6, Conditionnement 12 sachets de 85 g, EAN ou UPC 9520123456788, Prix d’achat hors TVA, à l’unité 0,62 €, Prix d’achat TVA comprise, à l’unité 0,65 €, Acheté d’habitude par 12, et + Détail ; En stock, 15, combien il en reste et la première date limite, Reçu… et Recompter… ; Lots : les 3 du lot L0912, à prendre d’abord, puis les 12 du lot L1203, chacun avec son jour d’arrivée, sa date limite et Détails ; Historique : « Reçu : 12 → 15 » et « Utilisé : 9 → 3 », chacun avec son jour, la suite cachée sous la barre d’Ajouter, Lier à…, Liens et Supprimer, en icônes ; tout en bas, les heures, la météo et C’est trop.](../assets/screens/fr/supply-items.png){ loading=lazy }](../assets/screens/fr/supply-items.png "Ouvrir l’image en grand")

## Les codes {#codes}

**Lire un code**, sur la page, lit un code-barres ou un QR code, puis vous attend :

- **Sur un téléphone** : l’appareil photo s’ouvre dans une fiche, avec la **lampe** quand votre téléphone en a une et le **zoom**. Il s’ouvre zoomé : tenez un petit code à 15 ou 20 cm, là où il est net. Android vous demande une fois si Sioul peut utiliser l’appareil photo ; refusé, la fiche le dit en une ligne et propose **Ouvrir une image** (une photo du code). L’appareil photo est listé avec les autres autorisations de Sioul dans Paramètres ▸ Appareils.
- **Sur un ordinateur** : **Ouvrir une image**, en déposer une sur la fiche, ou en coller une (Ctrl+V) : une photo, ou une capture de la page d’un fournisseur avec son code.

**Rien n’est pris sans vous.** Sur un téléphone, seul un code dans le cadre au milieu de l’image compte, si bien qu’une étiquette posée au bord de la table n’est jamais prise ; chaque code trouvé là est entouré où il est. Sous l’image, une ligne dit ce qu’est chacun, en mots : « Un code-barres (EAN-13) : 3 760 123 456 784, un numéro seulement », « Le code d’un médicament : à utiliser avant le 31 mars 2028, lot AB12 (et son numéro de produit) », « Un code (QRCode) : une adresse web, example.org ». Plusieurs codes : touchez-en un, ou choisissez avec les flèches. **L’utiliser** (Entrée) ouvre la fiche de l’article, ou celle d’un nouvel article remplie avec ce que dit le code ; pour un code-barres qu’aucun de vos articles n’a, cet appui demande aussi son nom aux bases publiques ([plus bas](#look-it-up)), jamais pour le code d’un médicament, le code propre à un magasin ou celui d’un livre. Quand aucune ne le connaît, Sioul dit « Aucune base publique ne connaît ce produit. » et son nom est prêt à être tapé. **Lire de nouveau** continue de chercher. Aucun son, aucune vibration, aucun flash. Pourquoi cela marche ainsi : une fiche qui se fermait à sa première lecture prenait ce qui venait en premier devant l’appareil photo, et ne disait rien de ce qu’elle avait trouvé.

Ce qu’il remplit :

- **Un EAN ou un UPC** (le code-barres d’une boîte) : un numéro seulement, jamais un nom ni une date. L’article qui a cet EAN s’ouvre, **Ajouter un lot** prêt ; ou, si aucun ne l’a, la fiche d’un nouvel article avec l’EAN rempli.
- **Un code GS1** (un petit carré Data Matrix sur les médicaments et les cosmétiques, un long GS1-128 sur les cartons, un QR code avec une adresse GS1) : l’EAN, et la **date limite**, le **numéro de lot** et le **nombre** du lot (ou son poids, quand l’unité est kg ou g). La date et le numéro appartiennent à un lot : la fiche de l’article propose **Ajouter un lot avec cette date et ce numéro de lot**, avec le nombre du code. Un nouvel article créé à partir d’un tel code est créé avec ce lot : sa fiche montre le nombre, la date et le numéro du code, écrits une seule fois quand vous le créez.
- **Tout autre QR code** : une adresse web proposée comme lien du produit, un texte comme sa note ; la fiche d’un nouvel article les prend tout de suite.

Un code ne contient jamais de nom ni de prix. Les codes qu’un magasin imprime lui-même (qui commencent par 2) et les livres sont gardés tels quels.

  [![La fiche « Lire un code » sur un téléphone, sur la page Stocks (Pour maintenant, Tous les articles et Inventaire, coupé, Maison derrière) : l’image de l’appareil photo, vide ici, avec « Tenez le code dans le cadre. » au-dessus d’un cadre vide au milieu ; dessous le zoom, un curseur à ×1.0, puis Ouvrir une image et Fermer.](../assets/screens/fr/supply-camera.png){ loading=lazy }](../assets/screens/fr/supply-camera.png "Ouvrir l’image en grand")

## Le chercher et comparer les prix {#look-it-up}

- **Le chercher**, seulement quand vous appuyez (ou **L’utiliser** sur un code qu’aucun article n’a) : demande cet EAN à Open Food Facts et à ses bases sœurs (beauté, animaux, autres produits), et remplit ce qui est vide : le nom, le conditionnement et une petite image. Ce que vous avez écrit n’est jamais remplacé. Elles reçoivent l’EAN seul, avec l’adresse internet (IP) de votre appareil, qu’Open Food Facts garde 3 ans. Hors de l’alimentation, elles connaissent peu de produits ; quand aucune ne le connaît, Sioul dit « Aucune base publique ne connaît ce produit. »
- **Comparer les prix**, seulement quand vous appuyez : votre navigateur ouvre une recherche web de l’EAN, Google Shopping par défaut. **⚙** ▸ **Comparer les prix avec** prend toute autre adresse, `{ean}` tenant la place de l’EAN.

## Les tâches qui utilisent des stocks {#tasks-that-use-supplies}

- **Dans le formulaire de la tâche**, la section **Stocks** (dès que vous en gardez) : un article et combien, une ligne chacun, **Ajouter un article**. C’est ce qu’elle prévoit d’utiliser : la page le compte aussitôt comme prévu, si bien que dix ventes arrivant avec huit cartes en stock rendent les cartes « épuisé » à leur arrivée, pas quand la huitième carte part.
- **Cochée faite**, où que vous la cochiez (une liste, Maintenant, sa fiche, la fenêtre de concentration, un agent, la ligne de commande, votre téléphone, un autre programme), ce qu’elle prévoyait est retiré du stock, sans question. La ligne d’état le dit : « C’est fait. Utilisé : 1 Timbres, 1 Enveloppes, 1 Cartes cadeaux. », avec **Changer…** à côté de **Comment ça s’est passé ?**, pour une deuxième enveloppe ou un article que personne n’avait prévu ; pour une tâche qui ne prévoyait rien, **Articles utilisés…**.
- **Sur une tâche faite**, sa fiche garde la section **Articles utilisés**, chaque ligne modifiable, **Ajouter un article** : à remettre juste des jours plus tard si vous voulez.
- **Rouverte**, ses stocks reviennent.
- **Une tâche qui revient** (chaque semaine) prend ce qu’elle prévoit à chaque tour fait ; **Changer…** remet ce tour juste.
- **Dans une liste qu’une autre personne partage avec vous** (celle d’un foyer, d’un ou d’une partenaire), une fourniture d’une tâche est le stock d’une seule personne, jamais des deux : une ligne que vous y ajoutez est la vôtre ; une que la propriétaire ou le propriétaire de la liste a ajoutée, ou une écrite avant, est la sienne. Cochée faite, elle est retirée du stock de cette personne seulement, même si chacun de vous garde une fourniture du même nom. Toute personne qui peut écrire dans une liste partagée peut y prévoir et y utiliser des fournitures, ce qui fait bouger le stock de sa ou son propriétaire : partager une liste en écriture, c’est confier ce stock.

## Ce qu’il faut pour un repas ou une sortie {#what-it-needs}

- **Ce qu’il faut**, sur la fiche d’un événement ou d’une tâche (**+** ▸ **Ce qu’il faut**) : une ligne chacune, sa quantité puis son nom, tapés d’un trait : « 250 g beurre », « 6 œufs », « Champagne ». Appuyez sur une ligne pour la changer ; videz-la pour l’enlever. Rien ne bouge dans vos stocks : ce sont des mots, que les autres agendas gardent et que certains montrent. Une réunion organisée par quelqu’un d’autre les garde dans votre propre fichier, jamais dans la réunion.
- **Préparer…**, à côté du titre d’un événement qui a besoin de quelque chose, fait l’une de deux tâches avant lui, dans votre liste pour les nouvelles tâches, pour vous uniquement : **Les courses**, une tâche qui rassemble ce qu’il faut à l’événement ; ou **La liste à emporter**, une simple liste à cocher, un groupe par personne qui a dit avoir quelque chose et **À trouver :** pour le reste, à cocher depuis n’importe quel agenda. Annuler l’enlève. **Plus de choix…** ouvre la feuille **Préparer ce qu’il faut**, où rien ne se tape : **Pour**, les choses choisies, chacune décochée laissée de côté ; **Les courses** ou **La liste à emporter** ; **Qui**, vous uniquement, sauf si vous cochez **Les invités de l’événement**, chacun alors assigné à la tâche, jamais invité ; **Liste**, l’agenda de l’événement quand il garde des tâches, sinon votre liste pour les nouvelles tâches. Sioul ne crée aucune liste sur un serveur. Plusieurs repas d’un coup : choisissez-les dans Agenda ▸ Liste, ou des tâches dans Tâches, puis **Préparer ce qu’il faut…** dans le ⋮ de la sélection. La liste à emporter suit ensuite d’elle-même : quand ce qu’il faut pour l’événement change, ou qu’une personne dit dans les courses ce qu’elle a, une nouvelle chose rejoint son groupe et une ligne pas encore cochée prend sa nouvelle quantité ; une ligne cochée n’est jamais touchée et aucune ligne n’est retirée. Ses règles sont dans **Règles**, parmi les préréglages, à éteindre si vous préférez.
- Une tâche avant un événement qui a des invités propose d’abord **Les invités de l’événement** dans son champ **Assigné à** : une pression assigne chaque invité qui n’y est pas encore (les élèves qui apportent chacun un tablier).
- **Une tâche qui rassemble** montre sa liste de travail sous **Ce qu’il faut** : ce qu’il faut aux événements avant lesquels elle vient, additionné (200 g et 250 g du même beurre font 450 g ; grammes et kilogrammes, millilitres et litres se convertissent ; les autres unités restent à part), puis ses propres lignes. Chaque ligne a sa case, ce qui manque à sa droite, et dessous ce que chaque personne a dit avoir. Cochez une ligne pour dire « j’ai le reste » : c’est compté comme acheté par vous. Décochez-la pour le reprendre. La fiche de l’événement dit alors « il manque 2 », ou « tout y est », et ouvre la tâche.
- **Entre personnes** : ce que chaque personne a est une ligne de la tâche, datée ; quiconque peut écrire dans la liste peut dire ce qu’une autre personne a (« Noé m’a dit qu’il en a six »), et la parole la plus récente l’emporte, sur chaque appareil, sans rien mettre de côté.

## Quand l’un baisse {#when-one-runs-low}

Quand ce qui reste d’un article est à son **Seuil** ou dessous, et qu’aucune tâche pour le réapprovisionner n’est ouverte, une est créée, une fois : « Réapprovisionner : timbres », avec l’étiquette `supplies`, pour ce à quoi sert l’article, dans son projet quand il en a un, dans la liste de **Les tâches pour réapprovisionner vont dans**. La ligne d’état dit où elle est allée. Le plan la place dans les heures de ce à quoi elle sert, comme toute tâche. Supprimée, elle n’est pas recréée avant le prochain compte ou la prochaine arrivée.

Cochée faite ici, elle demande **Combien en sont arrivés ?**, rempli avec **Acheté d’habitude par**. Faite dans un autre programme, ce qu’il est acheté d’habitude par arrive tout seul ; quand il n’en dit rien, la fiche de l’article le demande une fois.

## Pour aller plus loin {#going-further}

- **À la main, si vous voulez** : la liste est un fichier lisible, `sioul-supplies.toml` ; sa forme est [plus bas](#for-technical-readers).
- **Un agent IA que vous connectez** ([Utiliser un agent IA](ai-agent.md)) lit ce qu’une tâche prévoit d’utiliser et ce qu’elle a utilisé, là où il lit la tâche ; y marquer une tâche faite retire ses stocks comme ici. Il lit et écrit ce qu’il faut à un événement ou à une tâche et ce que chacun a, additionne n’importe quel ensemble, et prépare les courses ou la liste à emporter comme **Préparer…**.
- **Sur un appareil pas encore mis à jour** : les stocks ne voyagent qu’une fois que chacun de vos appareils a un Sioul qui les connaît ; d’ici là, chaque appareil garde les siens. Un Sioul plus ancien que les lots (0.1) montre chaque produit avec son total juste et sans lots, EAN ni nouveaux champs, et les garde tels quels ; ce qu’il reçoit devient un lot à part sur les appareils à jour.

## Pourquoi ça marche ainsi {#why-it-works-this-way}

Un nombre tenu à la main se trompe en silence, et le vérifier devient une corvée de plus. Sioul garde donc ce qui s’est passé (ce qui est arrivé, ce que chaque tâche a utilisé, chaque compte) et en tire le nombre : chaque nombre s’explique par son historique, une tâche rouverte rend ses stocks, et deux appareils qui en utilisent chacun n’écrivent jamais l’un par-dessus l’autre. « Stock bas » se dit de ce qui reste une fois que les tâches prévues ont le leur, pour que l’avertissement vienne quand les commandes arrivent, pas quand la dernière carte est partie. Et il se dit d’un mot, jamais d’un chiffre rouge à combattre : la tâche pour réapprovisionner entre dans le plan, où elle se fait en son temps.

Ce qu’il faut pour un repas n’est pas un stock : c’est dit sur le repas, dans la ligne standard que les agendas ont déjà pour cela (`RESOURCES` de la RFC 5545), pour qu’elle atteigne quiconque partage l’agenda et que les autres programmes la gardent. La somme n’est jamais gardée : elle est calculée à partir des événements tels qu’ils sont, si bien qu’un menu changé change les courses de tous ceux qui le partagent. La parole de chaque personne est une ligne à elle, datée, pour que deux téléphones qui cochent à la même minute n’écrivent jamais l’un sur l’autre. Rien de ce que quiconque écrit dans une liste partagée ne fait bouger vos propres stocks. La liste à emporter ajoute et met à jour, et ne retire jamais une ligne, car une ligne qu’une personne a cochée ou écrite à la main est la sienne : un menu qui change effacerait sinon ce qui était déjà dans le sac.

Le produit et ses lots sont séparés parce qu’une boîte achetée en mars et une achetée en juin sont le même produit avec deux dates limites : le produit tient ce qui ne change pas (son EAN, ses prix, quand il est bas), chaque lot ce qui est arrivé ce jour-là. Ce qu’une tâche utilise est pris dans le lot qui expire le premier, comme sur une étagère bien tenue. Vos articles gardés avant les lots sont devenus chacun un lot, qui tient leur compte.

Un code est lu sur votre appareil, et ne remplit que ce qu’il contient : un code-barres est un numéro, il trouve donc le produit, jamais son nom ; un code GS1 ajoute les dates et le lot, qui appartiennent à ce lot-là. Un nom ne vient que d’une base de produits, qui apprend ce que vous avez et d’où : Sioul n’en interroge donc une que quand vous appuyez sur **Le chercher**, dit ce qu’il envoie, et demande d’abord aux bases ouvertes, dont chacun peut réutiliser les données. Comparer les prix est une recherche dans votre navigateur, que vous pouvez diriger où vous voulez : aucune boutique n’est branchée.

Aucune autre application n’a été comparée pour cette page.

## Pour les lecteurs techniques {#for-technical-readers}

`sioul-supplies.toml`, à côté de `sioul-projects.toml` :

```toml
[[supply]]
id = "stamps"          # fait une fois à partir de son nom ; jamais changé
name = "Timbres"
category = "Poste"
area = "work"          # work, admin, household, leisure, joints par "+" ; rien : à toute heure
unit = ""              # rien : une pièce
buy = "1.39"
sell = ""
low_at = 10            # rien : jamais bas
bought_by = 50
project = ""
archived = false
ean = "4006381333931"  # 8, 12, 13 ou 14 chiffres, sa clé juste
packaging = "Carnet de 12"
buy_vat = "1.67"

[[supply.item]]        # un lot : ce qu’on en sait ; combien il en tient vient des mouvements
id = "…"
in = "2026-12-05"
expiry = "2027-06-30"
batch = "L2412"
```

Le fichier commence par `version = 2` depuis les lots.

Ce qui est arrivé et parti est dans `sioul-supplies-moves/`, un fichier par appareil, chacun écrit par son seul appareil ; les stocks d’une tâche sont des lignes de la tâche (`X-SIOUL-SUPPLY`, `X-SIOUL-SUPPLY-USED`). Les règles, la forme des fichiers et comment ils voyagent : [les stocks, pour les développeurs (en anglais)](https://sioul.aurelienpierre.com/dev/supplies.html).
