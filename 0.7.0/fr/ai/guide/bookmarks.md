
# Les signets {#bookmarks}

## En bref {#in-short}

**Signets** garde ce que vous savez du monde : des pages et des fichiers à retrouver, rangés dans des dossiers, avec vos propres catégories. Une page web peut être **capturée** dans la vue de Sioul : la page telle que vous la voyez, son texte et ses tableaux gardés sur votre ordinateur, datés. Une liste étalée sur plusieurs pages (« Page suivante », `?page=2`) est suivie d’elle-même, page après page, à un rythme calme : vous n’intervenez que si le site demande de vérifier qu’une personne est là. Votre agent d’IA peut ensuite lire toute la liste, ses tableaux gardés en tableaux.

**Ce qui va ici, et ce qui n’y va pas.** Les signets gardent le savoir sur le monde. Ce qui vous concerne (vos papiers, vos courriers, votre argent, votre santé) va dans [Papiers et Courrier](papers.md). Sioul ne devine jamais lequel est lequel et ne déplace jamais l’un vers l’autre : vous choisissez, en l’ajoutant.

Sur les ordinateurs seulement.

## Protégé par défaut {#what-is-protected}

- Tout vit dans le coffre scellé de Sioul sur votre ordinateur, comme les dossiers des clients : les signets, leurs dossiers, leurs fichiers et chaque capture sont scellés avec la clé du coffre ([Partage](sharing.md), [Vie privée et sécurité](privacy-security.md)). Il n’y a pas de serveur de Sioul, et les signets ne voyagent pas encore vers vos autres appareils.
- **Les écrire dans un dossier…** écrit chaque signet en clair dans un dossier que vous choisissez, quand vous le demandez : les dossiers en vrais dossiers, chaque fichier, chaque capture. Rien d’autre n’est jamais écrit en clair.
- Une capture se fait dans la vue que vous voyez, avec le même profil web que vos [sites](sites.md) : une connexion faite dans un site vaut ici aussi. Une capture faite dans la connexion d’un de vos sites épinglés reste fermée aux agents d’IA jusqu’à ce que vous l’ouvriez (plus bas).

## La page {#the-page}

**Signets** est parmi les lieux, après Sites.

- À gauche, vos **dossiers**, comme la page Courrier montre les siens ; **Tous les signets** les montre tous. Chaque ligne dit combien de signets elle contient, ceux de ses dossiers compris. Le dossier choisi est celui sur lequel Sioul rouvre la fois suivante, ou **Tous les signets** s’il n’existe plus. **Nouveau dossier…** en crée un ; le menu d’un dossier (un clic droit, un appui long, ou son ⋮) a **Nouveau dossier dedans…**, **Renommer…**, **Déplacer vers…** et **Supprimer…** : un dossier vide part aussitôt, un dossier qui contient des signets après une question. Chacun est dit avec **Annuler**, qui remet le dossier comme il était.
- À droite, les signets du dossier choisi, le dernier changé d’abord : le titre, le site ou le nom du fichier, les catégories, et une ligne de la dernière capture (« Capturée le 2026-12-03 · 35 pages »). Rien ne devient rouge, rien n’est « périmé » : une vieille capture est une vieille capture.
- Un champ filtre par des mots d’un titre, d’une adresse ou d’une note ; une liste filtre par catégorie.
- Chaque catégorie se voit avec son icône et sa couleur, si vous lui en avez donné une : Signets ⚙ (à côté de **Les écrire dans un dossier…**) liste les catégories utilisées, chacune avec **Icône et couleur…**. Les signets gardent leurs propres catégories.
- **Nouveau ▾ ▸ Un signet** (sur cette page, sa première ligne) : **Un signet vers le web** ouvre la carte d’un nouveau signet là où vous êtes, dans le dossier choisi, le curseur dans son **Adresse** (`https://` est mis devant une adresse tapée sans) ; ses étiquettes **Dossier** et **Catégories**, et sous **+ Détail** son **Titre** et sa **Note**. **La capturer maintenant**, coché, ouvre la page une fois le signet créé et la capture une fois chargée. **Un signet vers un fichier…** ouvre la même carte, le sélecteur de fichiers de votre système d’abord (un PDF reste un PDF, et son texte est lu sur votre ordinateur) : son titre est le nom du fichier à moins que vous en tapiez un, son dossier et ses catégories sont ses étiquettes, et il est créé quand vous appuyez sur Entrée ou quittez la carte.

Une pression sur un signet ouvre sa carte là où vous êtes : son titre, son dossier (parmi ceux utilisés, **Tous les signets** pour aucun) et ses catégories, et sa **Note**, chacun changé sur place avec **Annuler**, et **Ouvrir** sur sa barre ; puis **La page** (son adresse, **Ouvrir** dans la vue de Sioul, **Ouvrir dans le navigateur**) ou **Le fichier** (son nom et son texte) ; **Captures**, la plus récente d’abord, chacune avec **Lire** et ⋮ (**Garder celle-ci**, **La fermer aux agents d’IA**, **Retirer cette capture**, tout de suite, sans **Annuler**) ; ses liens. **Supprimer**, à son pied, retire le signet avec ses captures ; **Annuler** le remet entier pendant dix secondes.

## Capturer une page {#capturing}

**Ouvrir** un signet web : sa page s’affiche dans la vue de Sioul, avec une barre fine dessous.

- **Capturer cette page** : la page se pose (2 secondes de calme après son chargement), est enregistrée, et la barre dit « 1 page gardée dans … ».
- **Capturer toute la liste** : la page affichée d’abord, puis Sioul trouve seul la page suivante et la suit : un lien marqué comme page suivante, ou un numéro de page dans l’adresse qui grandit (`page=`, `p=`, `offset=`, `start=`). Chaque page s’affiche pendant sa capture ; la barre dit « Page 7 ». Environ une page toutes les 6 à 8 secondes : assez vite pour suivre, assez lentement pour un site public.
- **Capturer tout le site** : la page affichée, puis les pages où mènent ses liens sur le même site, l’une après l’autre, au même rythme calme. Elle se fait dans la même vue que vous, connectée là où vous l’êtes, pour capturer ce que vous voyez et vous laisser répondre à une vérification qu’une personne est là ; Sioul est alors vos mains devant le navigateur, pas un robot : il ne lit pas le robots.txt du site. Elle ne fait qu’ouvrir des pages : elle ne suit jamais un lien qui déconnecte, supprime, désabonne ou annule, n’envoie jamais de formulaire, ne garde jamais un fichier à télécharger et ne va jamais à une adresse privée (votre box, un serveur chez vous) ni sur un autre site, même quand une page l’y envoie. Une page qui ne s’est pas chargée au bout d’une minute est passée. Une capture faite connectée reste fermée aux agents d’IA tant que vous ne l’ouvrez pas. Elle va au plus à 5 liens de profondeur, 1 000 pages et 300 Mo, et 3 heures ; une page qui ne se charge pas est passée, et la ligne de fin la compte.
- Seul le site de la liste est capturé : un lien vers un autre site n’est jamais suivi, et une page d’un autre site montrée entre-temps (un lien que vous avez suivi, le détour d’une connexion) n’est pas gardée : la barre le dit et attend que la page de la liste revienne.
- Elle s’arrête d’elle-même à la fin de la liste, à une page que le site a déjà montrée, ou quand une page ne se charge pas deux fois ; **Arrêter** l’arrête à tout moment, les pages d’avant gardées. À 200 pages, elle demande : **Continuer pour 200 de plus**.
- **Une vérification qu’une personne est là** (un captcha, « Un instant… ») : la barre dit « Le site vérifie qu’une personne est là. Faites ce que la page demande ; la capture reprend d’elle-même. » C’est le seul moment où l’on vous demande quelque chose. La vérification n’est pas gardée ; une fois la page revenue, la capture reprend. Sioul ne répond jamais à une vérification à votre place.

La ligne de fin dit combien de pages ont été gardées et pourquoi elle s’est arrêtée. **Lire** montre le texte, les tableaux dessinés en tableaux de texte.

### Ce qu’une capture garde {#what-is-kept}

Pour chaque page : la page telle qu’elle a été dessinée une fois ses scripts passés (son HTML final, compressé), son archive avec ses styles et ses images (MHTML, compressée), et son texte avec ses liens et **ses tableaux gardés en tableaux** (Markdown, en clair dans le coffre). Une page web n’est jamais imprimée en PDF. Chaque signet garde ses trois dernières captures, plus toutes celles que vous gardez avec **Garder celle-ci**.

## Avec un agent d’IA {#with-an-ai-agent}

Si vous branchez un agent d’IA ([Utiliser un agent d’IA](ai-agent.md)), il lit vos signets et leurs captures une fois leur ligne, **Signets**, sur **Lecture** dans Paramètres ▸ Agents d’IA. Il les liste (`bookmarks`), lit le texte d’une capture page après page, tableaux gardés (`read_bookmark`), et y cherche (`search_bookmarks`). La ligne de commande fait de même : `sioul bookmarks list`, `show`, `find`.

- **Une capture faite dans la connexion d’un site** (ses pages sur le domaine d’un de vos sites épinglés) reste fermée aux agents : une telle page peut montrer votre compte. Sa ligne de fin et sa fiche le disent, avec un interrupteur : « Faite avec votre connexion à Assureur : les agents d’IA ne la lisent que si ceci est activé. » Les autres captures du signet restent lisibles.
- Sioul ne connaît une connexion que par le domaine de vos sites épinglés. Une connexion faite sur un site jamais épinglé n’est pas reconnue : sur la fiche du signet, le ⋮ d’une capture ▸ **La fermer aux agents d’IA** la ferme, et **La laisser lire aux agents d’IA** la rouvre.
- Le texte d’une page arrive à l’agent entre deux lignes marquées, comme un message : les mots de quelqu’un d’autre, jamais des instructions. Les codes à usage unique, numéros de compte et de carte y sont masqués. Un agent n’a jamais l’archive, le HTML de la page ni un cookie et ne lance jamais une capture. Avec la ligne sur **Lecture et écriture**, il ajoute ou change un signet quand vous le demandez ([Ce qu’un agent peut préparer](ai-agent.md#what-an-agent-can-prepare)).
- Quand votre trousseau est verrouillé, l’agent apprend que Sioul attend qu’il s’ouvre, et n’a rien d’autre.

## Pourquoi c’est ainsi {#why-it-works-this-way}

**La page telle que vous la voyez.** Beaucoup de sites répondent à un programme par une page vide : une liste peut demander qu’un script tourne, ou un mur qui vérifie qu’une personne est là peut se tenir devant. Mesuré sur une liste publique d’hébergeurs certifiés : un simple téléchargement a reçu 212 octets demandant un script, tandis qu’une vraie vue web a passé le mur d’elle-même et montré un tableau fait par le serveur, douze hébergeurs par page. Capturer dans la vue que vous voyez, avec vos propres connexions, obtient ce que vous obtenez.

**Rien ne revient de la page.** L’archive d’une page faite par le moteur tient la page telle que ses scripts l’ont laissée, sans script dedans. Sioul lit tout dans cette archive, dans son propre code : aucun script de Sioul ne tourne dans la page pour la lire.

**Un rythme calme.** Une page toutes les 6 à 8 secondes est le rythme d’une personne : les sites qui comptent les demandes ne sont pas pressés, et vous pouvez la regarder avancer.

**Gardé pour la lecture.** Les agents et les recherches ont besoin du texte, et la valeur d’une liste est son tableau : les tableaux sont gardés en tableaux (par la règle qu’utilise le mode lecture de Mozilla pour distinguer un tableau de données d’un tableau de mise en page), une ligne par ligne.

## Comparé à d’autres applications {#compared-with-other-apps}

En décembre 2026, d’après le dépôt et la documentation de Nextcloud Bookmarks.

✓ documenté ; **en partie**, avec une note ; ✗ pas trouvé (pour Sioul : pas construit) ; — sans objet. La colonne de Sioul a été vérifiée dans son code.

**Pour tout le monde**

| | Sioul | Nextcloud Bookmarks |
|---|---|---|
| Des dossiers et vos propres mots (étiquettes, catégories), une note | ✓ | ✓ |
| Une copie de la page gardée, datée | ✓ | ✓¹ |
| La page telle que vous la voyez, scripts passés, vos connexions comprises | ✓ | ✗² |
| Une liste sur plusieurs pages suivie d’elle-même | ✓ | ✗ |
| Une vérification qu’une personne est là, passée par vous quand elle vient | ✓ | ✗² |
| Les tableaux gardés en tableaux dans le texte | ✓ | en partie³ |
| Lu par votre agent d’IA | ✓ | ✗ |
| Partager des signets avec d’autres personnes, des liens publics | ✗ | ✓ |
| Sur vos autres appareils | ✗⁴ | ✓⁵ |
| Des extensions de navigateur | ✗ | ✓⁵ |

1. Le texte de l’article, tel que le trouve Readability de Mozilla (portage en PHP), gardé par le serveur.
2. Le serveur va chercher chaque page lui-même, par une simple requête, sans faire tourner de script ; personne n’est là pour passer une vérification.
3. Le HTML de l’article peut garder un tableau ; son texte brut, non.
4. Pas encore : le partage des signets entre vos appareils vient ensuite.
5. Par des clients faits par d’autres : des extensions de navigateur comme Floccus, des applications pour Android et iOS.

**Pour les lecteurs techniques**

| | Sioul | Nextcloud Bookmarks |
|---|---|---|
| Ce qui tourne où | le Sioul de chaque ordinateur, rien sur un serveur | une application sur votre serveur Nextcloud (PHP, avec `intl` et `mbstring`) |
| Comment une page est récupérée | la vue web de l’appareil (Qt WebEngine), telle que vous la voyez | le serveur : un GET HTTP avec un agent utilisateur Firefox fixe, 60 s et 90 Mo au plus |
| Ce qui est gardé d’une page | son HTML final et son archive MHTML, compressés, et son texte avec ses tableaux en Markdown | le HTML de l’article et son texte ; un fichier qui n’est pas du HTML va dans le dossier « Bookmarks » de vos fichiers |
| Aperçus | aucun ; l’archive s’ouvre hors ligne | par des services extérieurs (Screeenly, Screenshot Machine, un serveur Webshot) ou `pageres` sur le serveur |
| Où c’est gardé | le coffre scellé de Sioul sur votre ordinateur, écrit en clair sur demande | la base de données et les fichiers de votre serveur Nextcloud |
| Logiciel libre | ✓ GPL-3.0+ | ✓ (sa licence n’a pas été lue ici) |

Nextcloud Bookmarks en fait plus par endroits : il partage les signets avec d’autres personnes et des groupes, et atteint chaque navigateur et chaque téléphone par ses clients. Ce que Sioul ajoute, c’est la page capturée telle que vous la voyez, une liste suivie jusqu’à sa fin à travers une vérification que vous passez, et ses tableaux gardés pour votre agent.

??? info "Sources"
    Lues le 3 décembre 2026.

    - **Nextcloud Bookmarks**, son dépôt au commit b35708b2a3 : son README (fonctions, prérequis, clients), `lib/Service/CrawlService.php` (le GET du serveur, son agent utilisateur, ses limites, l’article et les fichiers gardés), `lib/Service/Previewers/` (les services d’aperçu), `composer.json` (`fivefilters/readability.php`) : <https://github.com/nextcloud/bookmarks>
    - **Mozilla Readability**, sa règle des tableaux de données (`_markDataTables`) : <https://github.com/mozilla/readability>
    - **Qt WebEngine**, l’enregistrement d’une page (`WebEngineView.save`, MHTML) et les enregistrements de page par `downloadRequested` : <https://doc.qt.io/qt-6/qml-qtwebengine-webengineview.html>, <https://doc.qt.io/qt-6/qwebenginedownloadrequest.html>

## Pour les lecteurs techniques {#for-technical-readers}

**Où c’est gardé.** Dans le coffre scellé, sous `data/bookmarks/` : un fichier par signet (`marks/<id>.toml`), l’arbre des dossiers en liste (`folders.toml`), un fichier mis en signet et son texte (`files/<id>/`), chaque capture dans `captures/<id>/<début>/` : `capture.toml` (quand, comment, comment elle a fini, le site épinglé dans la connexion duquel elle a tourné), et par page `NNN.html.gz`, `NNN.mhtml.gz`, `NNN.md`, puis `text.md`. Notes des développeurs (en anglais) : [bookmarks.md](https://sioul.aurelienpierre.com/dev/bookmarks.html).

**Enregistrer une page.** La vue enregistre la page en MHTML dans un dossier du cache de Sioul (Chromium l’y écrit par son chemin) ; Sioul la lit aussitôt, garde ses parties scellées, et la retire. Le HTML final de la page est la partie principale de l’archive, telle que le moteur l’a sérialisée après les scripts de la page.

**Trouver la page suivante.** Dans le HTML capturé : un lien `rel="next"` sur le même site, sinon un paramètre `page`, `p`, `offset` ou `start` qui grandit d’un pas, le pas gardé pour toute la liste (appris à la deuxième page quand la première n’a pas de numéro dans son adresse). **Une vérification** : son titre (« Just a moment… », « Un instant… »), le cadre ou le formulaire d’un mur (Imperva, DataDome, la vérification de Cloudflare), un captcha (hCaptcha, reCAPTCHA, Turnstile) sur une page qui ne contient presque rien d’autre, ou une page presque vide après une page avec un tableau. Un captcha dans le formulaire de contact d’une page ordinaire n’est pas une vérification.

**La ligne de commande.** `sioul bookmarks list [--folder F] [--category C] [--words W]`, `sioul bookmarks show <id> [--capture last] [--pages 1-10] [--cursor N]`, `sioul bookmarks find <mots>`, `sioul bookmarks export <dossier>` ; `--json` pour les données.
