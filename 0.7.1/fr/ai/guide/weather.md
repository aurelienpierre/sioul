
# La météo et l’air {#the-weather-and-the-air}

## En bref {#in-short}

- La ligne d’état montre le temps qu’il fait en un lieu que vous choisissez : maintenant et, là où la fenêtre a la place, les deux prochaines heures. Un clic montre les quatre prochaines heures et les moments des jours à venir.
- À côté de chaque heure, la qualité de l’air en petite icône : un point pour un air bon, jusqu’à six pour un air extrêmement mauvais. Pointez-la, ou laissez un lecteur d’écran la dire : « Air dégradé ».
- Une ligne pour l’effort dehors n’apparaît que quand quelque chose est élevé, et dit quoi et à partir de quand : « Effort dehors : pollens de graminées élevés cet après-midi. » Rien d’élevé, pas de ligne.
- La ligne d’état ne dit l’air que quand il est dégradé ou pire ; un air bon ou moyen reste dans le panneau de la météo.
- **Paramètres ▸ Affichage ▸ Météo ▸ Afficher la qualité de l’air, les pollens et les poussières** éteint le tout, et cesse de le demander.

## Choisir un lieu {#choosing-a-place}

Cliquez sur la météo dans la ligne d’état (sur un téléphone, touchez-la) : sans lieu, elle propose d’en choisir un. Tapez une ville ou un village et appuyez sur Entrée, puis choisissez-le parmi les lieux de ce nom, chacun avec sa région et son pays. **Changer de lieu**, en bas du panneau, le refait. Le lieu ne sert qu’à la météo et à l’air.

## Ce que montre le panneau {#the-pop-up}

- **Maintenant**, puis les **quatre prochaines heures**, puis les **moments des jours à venir** (ce soir, cette nuit, demain matin…) : chacun avec l’icône de son temps, sa température (la plus basse et la plus haute sur un moment de la journée), une goutte avec la probabilité de pluie quand elle atteint 20 %, et l’icône du niveau de l’air (sur un moment de la journée, celui de sa pire heure).
- **La ligne pour l’effort dehors**, en dessous, seulement quand quelque chose est élevé.
- **D’où viennent les données** : Open-Meteo pour la météo ; Open-Meteo et le service Copernicus de surveillance de l’atmosphère pour l’air.
- **Changer de lieu**.

La prévision est redemandée quand elle a une demi-heure, tant que Sioul tourne ; l’air, les pollens et les poussières avec elle, dans le même passage.

## Le niveau de l’air {#the-air-in-words}

L’air, c’est l’indice européen de la qualité de l’air, heure par heure : six classes, de la plus propre à la plus polluée, chacune nommée comme l’Agence européenne pour l’environnement la nomme (en français, comme l’indice ATMO). L’icône les compte comme un dé :

| Points | Classe |
|---|---|
| 1 | Air bon |
| 2 | Air moyen |
| 3 | Air dégradé |
| 4 | Air mauvais |
| 5 | Air très mauvais |
| 6 | Air extrêmement mauvais |

À partir de « dégradé », l’icône est un peu plus foncée, et la ligne d’état dit l’air en deux mots (« Air dégradé ») à côté de la météo tant que l’heure en cours ou l’une des quatre suivantes est dégradée ou pire. Sur une fenêtre étroite et sur un téléphone, la ligne garde sa place : l’air est dans le panneau, et sur la carte du téléphone.

## La ligne pour l’effort dehors {#effort-outdoors}

Elle regarde les lignes que montre le panneau, et nomme chaque chose élevée, avec la première ligne où elle l’est :

| Quoi | Dit à partir de |
|---|---|
| L’air | air dégradé ou pire |
| Un pollen (aulne, bouleau, graminées, armoise, olive, ambroisie) | son niveau « élevé », sur la ligne (un moment de la journée : sa moyenne) |
| Poussières du désert | 45 µg/m³ |

« Effort dehors : air dégradé dès 15:00, pollens de graminées élevés cet après-midi. » Elle dit ce qui est élevé et quand, rien de plus : vous savez ce qu’un effort dehors vous coûte, et quand le déplacer. Les pollens ne sont mesurés qu’en Europe, à leur saison ; ailleurs la ligne ne parle que de l’air et des poussières.

**Sur la carte du téléphone**, sur l’écran d’accueil ([La fenêtre et la connexion](first-steps.md)), la même ligne s’affiche au-dessus de la météo tant que quelque chose est élevé dans les cases de cette heure, et change avec les heures.

## Éteindre l’air {#hiding-the-air}

**Paramètres ▸ Affichage ▸ Météo ▸ Afficher la qualité de l’air, les pollens et les poussières** : décochez-la, et l’air, les pollens et les poussières ne sont plus demandés ni affichés, nulle part, et ce qui en était gardé est effacé. Cochez-la de nouveau pour les retrouver. Le réglage voyage avec vos autres réglages vers vos autres appareils.

## Ce qui quitte votre appareil {#what-leaves-your-device}

Avec un lieu choisi, Sioul demande à Open-Meteo la prévision, et l’air, les pollens et les poussières en une seule demande à un autre de ses services, avec les seules coordonnées de ce lieu, arrondies à deux décimales (environ un kilomètre), au plus une fois par demi-heure ; sans compte, sans clé. Pour trouver un lieu, le nom que vous tapez va à la recherche d’Open-Meteo. Sans lieu, ou avec la qualité de l’air éteinte, rien n’est demandé pour l’air ([Vie privée et sécurité](privacy-security.md)).

## Avec un agent d’IA {#with-an-ai-agent}

Un agent que vous connectez ([Avec un agent d’IA](ai-agent.md)) lit la météo et l’air tels que Sioul les a reçus en dernier, avec chaque valeur : la température de chaque heure, la probabilité de pluie et l’air, la mesure de chaque polluant, les poussières et les pollens, et la même ligne que la fenêtre. Il n’allume ou n’éteint **Afficher la qualité de l’air, les pollens et les poussières** que quand vous le lui demandez, et la fenêtre le dit, avec **Annuler**.

## Pourquoi c’est ainsi {#why-it-works-this-way}

- **Heure par heure, partout.** L’indice européen de la qualité de l’air se calcule à partir des mesures horaires de chaque polluant depuis que l’Agence européenne pour l’environnement l’a révisé en décembre 2024, ses classes tirées des lignes directrices 2021 de l’Organisation mondiale de la santé (particules fines : 5 µg/m³ sur un an, 15 sur un jour). L’indice ATMO français est un indice du jour, publié pour aujourd’hui et demain, et ses seuils sont ceux de l’indice européen d’avant cette révision ; le Conseil national de l’air a demandé en mai 2026 qu’il soit adapté à l’indice révisé. Pour avancer ou retarder une sortie d’une heure ou deux, et partout, Sioul prend l’indice européen heure par heure, d’Open-Meteo, et nomme ses classes en français comme l’indice ATMO.
- **Une icône, pas un mot.** Un mot comme « moyen » à côté d’une température et d’un pourcentage ne disait pas ce qu’il mesurait. Les points de l’icône augmentent avec la pollution, et son nom dit « Air moyen » à qui la pointe ou utilise un lecteur d’écran. La goutte dit quel nombre est la probabilité de pluie.
- **Ce qui est élevé, pas quoi faire.** À partir d’un air dégradé, l’Agence européenne pour l’environnement invite les personnes sensibles à envisager de réduire les activités intenses dehors, et tout le monde à partir d’un air mauvais ; les niveaux de pollen sont classés selon la part des personnes allergiques qui ont des symptômes (MétéoSuisse : aulne et bouleau élevés dès 70 grains/m³, graminées dès 50, armoise dès 15, ambroisie dès 11 ; olive au-delà de 200 pour le Réseau espagnol d’aérobiologie) ; et les études ne trouvent pas de seuil unique qui convienne à tout le monde. La ligne nomme donc le niveau et l’heure, pour tout effort, marcher, rouler, courir ou porter des courses, et vous laisse le reste. Elle n’affirme rien de médical.
- **Le calme.** L’exercice en plein air garde plus de bienfaits que de torts, sauf dans un air très pollué : dans un modèle des particules fines face aux bienfaits de l’activité, une demi-heure de vélo par jour ne s’équilibrait qu’à 160 µg/m³ (Tainio et al. 2016), bien au-delà du seuil de la pire classe, 140. Alors ni couleur, ni alarme, et pas de ligne du tout tant que rien n’est élevé.
- **Demandé avec la météo, réglé dans les Réglages.** L’air, les pollens et les poussières viennent en une seule demande, faite dans le même passage que la prévision, jamais seule, avec les mêmes coordonnées. La météo s’affiche sur chaque page, son interrupteur vit donc dans les Réglages, une seule fois ; le panneau ne garde que la météo.

Plus dans [ce que dit la recherche](https://sioul.aurelienpierre.com/dev/research.html), constat 98, et dans la note de conception sur [la météo et l’air](https://sioul.aurelienpierre.com/dev/weather.html) (en anglais).
