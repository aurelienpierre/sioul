---
description: Les stocks dans Sioul – ce que vous utilisez ou vendez (timbres, enveloppes, cartes, nourriture du chat) et combien il en reste, compté à partir de ce qui est arrivé et de ce que vos tâches ont utilisé ; une tâche pour réapprovisionner créée une fois quand l’un baisse, jamais un chiffre en rouge.
---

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
- **⚙** : **Les tâches pour réapprovisionner vont dans** : une liste de tâches, sinon là où vont les démarches de Santé ; **Comparer les prix avec** : l’adresse qu’ouvre **Comparer les prix** ; **Icônes et couleurs des catégories** : chaque catégorie utilisée, avec **Icône et couleur…**. L’icône d’une catégorie se voit avant son nom, en tête de son groupe, et sa couleur si vous lui en avez donné une.
- **Lire un code** : un article trouvé ou fait d’après son code-barres ([Les codes](#codes)).

## Un article {#a-supply}

Un article est un **produit**, ce qui est pareil pour chacune de ses boîtes, et ses **lots**, chaque lot ou boîte arrivé, avec son propre compte et ses dates.

**Nouvel article**, puis, d’abord :

- **Nom** : « Timbres », « Cartes cadeaux ».
- **EAN ou UPC** : les chiffres sous son code-barres, avec **Lire un code**, **Le chercher** et **Comparer les prix** dessous ([plus bas](#codes)).
- **Catégorie** : un mot à vous (« Poste », « Boutique ») ; celles en usage sont proposées sous le champ.
- **Conditionnement** : « boîte de 10 », « 500 g ».
- **Unité** : rien pour une pièce, « g », « m », « feuilles ».
- **Seuil** : en dessous de combien il est bas, de ce qui reste une fois que les tâches prévues ont le leur ; vide, jamais bas.
- **À quoi il sert** : le travail, vos démarches, les loisirs, comme pour une tâche ; rien de coché, il se montre à toute heure.
- **Combien il y en a maintenant** : le premier compte, son premier lot.

Derrière **Plus** : le **prix d’achat** hors TVA et TVA comprise et le **prix de revente**, à l’unité, comme vous les écrivez ; **Acheté d’habitude par** (combien arrivent par commande : ce qu’apporte une tâche pour réapprovisionner une fois faite) ; la **référence du fournisseur** ; **votre propre code** (SKU) ; un **lien** (la page du fournisseur) ; une **note** ; **Ses tâches pour réapprovisionner vont dans le projet** ; et **vos propres champs** : **Ajouter un champ à tous les articles…** donne à chaque article un champ à vous (une ligne, un texte, un nombre, un montant, un jour, un choix, oui ou non), comme les fiches des clients ont les leurs. Retiré, un champ se cache ; ce qui y était écrit reste.

Une pression sur un article ouvre sa fiche :

- **Ce que c’est** : les champs du produit, chacun enregistré quand vous le changez.
- **En stock** : le total du produit, avec **Reçu…** (tant sont arrivés : un nouveau lot, avec sa date limite et son numéro de lot quand vous les connaissez) et **Recompter…** (il y en a tant maintenant). Recompter est la façon de remettre un nombre juste, à tout moment ; rien ne vous demande jamais d’en vérifier un. Un stock sous zéro est montré tel quel, avec ce mot. La date limite la plus proche se lit sur la ligne de la page : « reste 9 · à consommer avant le 31 janvier ».
- **Lots** : chaque lot ou boîte arrivé, celui qui expire le premier en haut : combien il en reste dedans, quand il est arrivé, sa date limite, son numéro de lot. **Détails** ouvre son jour d’arrivée, sa date limite, son lot, sa commande (un numéro ou une page), le courriel de la commande (**Choisir un courriel…** parmi les vôtres) et **Compter** pour ce lot seul. Ce qu’une tâche utilise est pris dans le lot qui expire le premier. Les épuisés sont repliés sous la liste.
- **Prévu** : les tâches ouvertes qui l’utiliseront, chacune ouvrant sa tâche.
- **Historique** : ce qui est arrivé et parti, le plus récent d’abord, chacun disant pourquoi et ce qui restait après (« Utilisé : 1 → 11 », avec sa tâche) ; **Tout l’historique** montre au-delà des dix derniers.
- **Archiver** : un article qui a un historique n’est jamais supprimé ; archivé, il quitte les listes, et **Le reprendre** le ramène.

  [![La fiche d’un article à la largeur d’un téléphone, Pâtée pour chat, poulet : En stock, 15, « reste 15 · à consommer avant le samedi 30 janvier 2027 », Reçu… et Recompter… ; Lots : « 3 · arrivé le mardi 1er septembre · à consommer avant le samedi 30 janvier 2027 · lot L0912 » d’abord, puis « 12 · arrivé le mercredi 2 décembre · à consommer avant le mardi 29 juin 2027 · lot L1203 », chacun avec Détails ; Prévu ; Historique : Reçu 12, Utilisé 9, Reçu 12.](../assets/screens/fr/supply-items.png){ loading=lazy }](../assets/screens/fr/supply-items.png "Ouvrir l’image en grand")

## Les codes {#codes}

**Lire un code**, sur la page ou sous l’EAN d’un article, lit un code-barres ou un QR code, puis vous attend :

- **Sur un téléphone** : l’appareil photo s’ouvre dans une fiche, avec la **lampe** quand votre téléphone en a une et le **zoom**. Il s’ouvre zoomé : tenez un petit code à 15 ou 20 cm, là où il est net. Android vous demande une fois si Sioul peut utiliser l’appareil photo ; refusé, la fiche le dit en une ligne et propose **Ouvrir une image** (une photo du code). L’appareil photo est listé avec les autres autorisations de Sioul dans Réglages ▸ Appareils.
- **Sur un ordinateur** : **Ouvrir une image**, en déposer une sur la fiche, ou en coller une (Ctrl+V) : une photo, ou une capture de la page d’un fournisseur avec son code.

**Rien n’est pris sans vous.** Sur un téléphone, seul un code dans le cadre au milieu de l’image compte, si bien qu’une étiquette posée au bord de la table n’est jamais prise ; chaque code trouvé là est entouré où il est. Sous l’image, une ligne dit ce qu’est chacun, en mots : « Un code-barres (EAN-13) : 3 760 123 456 784, un numéro seulement », « Le code d’un médicament : à consommer avant le 31 mars 2028, lot AB12 (et son numéro de produit) », « Un code (QRCode) : une adresse web, example.org ». Plusieurs codes : touchez-en un, ou choisissez avec les flèches. **L’utiliser** (Entrée) remplit la fiche de l’article, qui dit ensuite ce qu’elle a rempli, avec **Annuler**. **L’utiliser et le chercher**, pour un simple code-barres, le demande aussi aux bases publiques, seulement sur cet appui. **Lire de nouveau** continue de chercher. Aucun son, aucune vibration, aucun flash. Pourquoi cela marche ainsi : une fiche qui se fermait à sa première lecture prenait ce qui venait en premier devant l’appareil photo, et ne disait rien de ce qu’elle avait trouvé.

Ce qu’il remplit :

- **Un EAN ou un UPC** (le code-barres d’une boîte) : un numéro seulement, jamais un nom ni une date. L’article qui a cet EAN s’ouvre, **Ajouter un lot** prêt ; ou, si aucun ne l’a, la fiche d’un nouvel article avec l’EAN rempli. Sur un article sans EAN, l’EAN est rempli.
- **Un code GS1** (un petit carré Data Matrix sur les médicaments et les cosmétiques, un long GS1-128 sur les cartons, un QR code avec une adresse GS1) : l’EAN, et la **date limite**, le **numéro de lot** et le **nombre** du lot (ou son poids, quand l’unité est kg ou g). La date et le numéro appartiennent à un lot : lu depuis la fiche d’un article, il propose **Ajouter un lot avec cette date et ce numéro de lot**.
- **Tout autre QR code** : une adresse web proposée comme lien du produit, un texte comme sa note.

Un code ne contient jamais de nom ni de prix. Les codes qu’un magasin imprime lui-même (qui commencent par 2) et les livres sont gardés tels quels.

  [![La fiche « Lire un code » sur un téléphone : l’image de l’appareil photo avec un cadre au milieu et « Tenez le code dans le cadre. » ; dessous le zoom (et la lampe, sur un téléphone qui en a une), puis Ouvrir une image et Fermer.](../assets/screens/fr/supply-camera.png){ loading=lazy }](../assets/screens/fr/supply-camera.png "Ouvrir l’image en grand")

## Le chercher et comparer les prix {#look-it-up}

- **Le chercher**, seulement quand vous appuyez : demande cet EAN à Open Food Facts et à ses bases sœurs (beauté, animaux, autres produits), et remplit ce qui est vide : le nom, le conditionnement et une petite image. Ce que vous avez écrit n’est jamais remplacé. Elles reçoivent l’EAN seul, avec l’adresse internet (IP) de votre appareil, qu’Open Food Facts garde 3 ans. Hors de l’alimentation, elles connaissent peu de produits ; quand aucune ne le connaît, Sioul dit « Aucune base publique ne connaît ce produit. »
- **Comparer les prix**, seulement quand vous appuyez : votre navigateur ouvre une recherche web de l’EAN, Google Shopping par défaut. **⚙** ▸ **Comparer les prix avec** prend toute autre adresse, `{ean}` tenant la place de l’EAN.

## Les tâches qui utilisent des stocks {#tasks-that-use-supplies}

- **Dans le formulaire de la tâche**, la section **Stocks** (dès que vous en gardez) : un article et combien, une ligne chacun, **Ajouter un article**. C’est ce qu’elle prévoit d’utiliser : la page le compte aussitôt comme prévu, si bien que dix ventes arrivant avec huit cartes en stock rendent les cartes « épuisé » à leur arrivée, pas quand la huitième carte part.
- **Cochée faite**, où que vous la cochiez (une liste, Maintenant, sa fiche, la fenêtre de concentration, un agent, la ligne de commande, votre téléphone, un autre programme), ce qu’elle prévoyait est retiré du stock, sans question. La ligne d’état le dit : « C’est fait. Utilisé : 1 Timbres, 1 Enveloppes, 1 Cartes cadeaux. », avec **Changer…** à côté de **Comment c’était ?**, pour une deuxième enveloppe ou un article que personne n’avait prévu ; pour une tâche qui ne prévoyait rien, **Articles utilisés…**.
- **Sur une tâche faite**, sa fiche garde la section **Articles utilisés**, chaque ligne modifiable, **Ajouter un article** : à remettre juste des jours plus tard si vous voulez.
- **Rouverte**, ses stocks reviennent.
- **Une tâche qui revient** (chaque semaine) prend ce qu’elle prévoit à chaque tour fait ; **Changer…** remet ce tour juste.

## Quand l’un baisse {#when-one-runs-low}

Quand ce qui reste d’un article est à son **Seuil** ou dessous, et qu’aucune tâche pour le réapprovisionner n’est ouverte, une est créée, une fois : « Réapprovisionner : timbres », avec l’étiquette `supplies`, pour ce à quoi sert l’article, dans son projet quand il en a un, dans la liste de **Les tâches pour réapprovisionner vont dans**. La ligne d’état dit où elle est allée. Le plan la place dans les heures de ce à quoi elle sert, comme toute tâche. Supprimée, elle n’est pas recréée avant le prochain compte ou la prochaine arrivée.

Cochée faite ici, elle demande **Combien en sont arrivés ?**, rempli avec **Acheté d’habitude par**. Faite dans un autre programme, ce qu’il est acheté d’habitude par arrive tout seul ; quand il n’en dit rien, la fiche de l’article le demande une fois.

## Pour aller plus loin {#going-further}

- **À la main, si vous voulez** : la liste est un fichier lisible, `sioul-supplies.toml` ; sa forme est [plus bas](#for-technical-readers).
- **Un agent IA que vous connectez** ([Utiliser un agent IA](ai-agent.md)) lit ce qu’une tâche prévoit d’utiliser et ce qu’elle a utilisé, là où il lit la tâche ; y marquer une tâche faite retire ses stocks comme ici. Il n’a pas d’outil à lui pour les stocks.
- **Sur un appareil pas encore mis à jour** : les stocks ne voyagent qu’une fois que chacun de vos appareils a un Sioul qui les connaît ; d’ici là, chaque appareil garde les siens. Un Sioul plus ancien que les lots (0.1) montre chaque produit avec son total juste et sans lots, EAN ni nouveaux champs, et les garde tels quels ; ce qu’il reçoit devient un lot à part sur les appareils à jour.

## Pourquoi ça marche ainsi {#why-it-works-this-way}

Un nombre tenu à la main se trompe en silence, et le vérifier devient une corvée de plus. Sioul garde donc ce qui s’est passé (ce qui est arrivé, ce que chaque tâche a utilisé, chaque compte) et en tire le nombre : chaque nombre s’explique par son historique, une tâche rouverte rend ses stocks, et deux appareils qui en utilisent chacun n’écrivent jamais l’un par-dessus l’autre. « Stock bas » se dit de ce qui reste une fois que les tâches prévues ont le leur, pour que l’avertissement vienne quand les commandes arrivent, pas quand la dernière carte est partie. Et il se dit d’un mot, jamais d’un chiffre rouge à combattre : la tâche pour réapprovisionner entre dans le plan, où elle se fait en son temps.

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
area = "work"          # work, admin, leisure, joints par "+" ; rien : à toute heure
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
