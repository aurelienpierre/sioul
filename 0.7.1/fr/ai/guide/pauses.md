
# Temps libre et C’est trop {#free-time-and-too-much}

La ligne d’état (la barre de titre de la fenêtre sur un ordinateur, la ligne du bas sur un téléphone) commence par une porte qui dit à quoi sert maintenant ; derrière elle, la carte **Maintenant** contient tout ce que vous pouvez dire de maintenant, **Temps libre** parmi le reste, pour un bon moment que vous voulez saisir : il fait beau maintenant, l’énergie est là maintenant. **C’est trop**, à part, tout au bout de la ligne, une main ouverte, est pour un moment de trop. Ils ne sont ni au même endroit, ni du même nom, ni du même aspect, et ne font pas la même chose, pour qu’on ne prenne jamais l’un pour l’autre. **C’est trop** garde ses mots sur un téléphone aussi : à un appui, toujours.

Tous deux agissent sur le plan de votre journée : quand finit le travail du jour, ce que tient la journée, et ce qui va aux jours suivants.

Sioul n’est pas un service d’urgence. Il ne vous surveille pas, et n’agit que lorsque vous appuyez sur l’un d’eux.

## Ce que vous dites de maintenant {#what-you-say-about-now}

Un clic ou un appui sur la porte de la ligne d’état ouvre la carte **Maintenant**. Dans l’ordre :

- **Maintenant** : à quoi sert le moment, jusqu’à quand, et si c’est vous qui l’avez dit ou le plan (« Repas jusqu’à 10:42, à votre demande. »), puis ce qui vient ensuite. Le chemin du retour depuis ce que vous avez dit est là, et seulement là : **J’ai fini** et l’autre repas à la place, pendant un repas que vous avez commencé ; à l’heure d’un repas **Je mange**, **Plus tard** et **Pas aujourd’hui** ; **Je me lève** pendant une sieste ou une nuit que vous avez dite ; **Revenir du temps libre**, **Garder ma fin habituelle** et **Rien du tout**, pendant le temps libre ; **Revenir aux heures habituelles** après **Je travaille** ; **Reprendre le plan du jour** le jour où vous l’avez close.
- **Vous pouvez dire**, chacun avec sa fin, dite avant que vous appuyiez : **Je mange** (quel repas, jusqu’à quand ; ⇕ pour un autre), **Je dors** (de jour une sieste, le soir la nuit : « sieste, jusqu’à 14:30 », « nuit, jusqu’à 7:00 » ; ⇕ pour l’autre, et **Réveil à…** pour le réveil de cette nuit-là), **Je travaille** (jusqu’à la fin du moment où vous êtes, une heure, deux heures, jusqu’à ce soir : [Je travaille](hours.md#work-now)), **Temps libre** (jusqu’à votre retour, ou après le repas pendant un repas que vous avez commencé), **Travail fini pour aujourd’hui** pendant les heures de travail ou de démarches, et **Où j’en suis…**, une ligne sur là où vous en étiez, pour votre retour. Un appui le dit tout de suite, avec **Annuler** pendant dix secondes ; rien ne vous demande de confirmer.
- **Ce qui vous joint** : Comme d’habitude, Ne pas déranger ou Joignable, Tout laisser passer, et le reste de [Ce qui vous joint](notifications.md#the-button-and-its-card).
- Sur un téléphone, **Sons…**, qui n’ont pas de place dans sa ligne.
- À son pied, une fois : « Ce que vous dites ici vaut sur tous vos appareils. » (ou, sur un appareil qui ne partage pas l’heure, que cela ne vaut que pour lui), et **?** pour ce qui passe avant.

La touche Tab atteint la porte, puis les autres boutons de la ligne, puis **C’est trop**. Entrée, Espace ou la flèche vers le bas ouvre la carte ; Échap la ferme et rend la main à la porte. Aucune touche de lettre nulle part.

### Ce qui passe avant {#what-comes-first}

Une seule règle, que dit le **?** de la carte : ce que vous dites passe avant le plan. Ce que vous dites en dernier remplace ce que vous aviez dit, sauf un repas, qui se glisse dedans : ce que vous faisiez reprend après lui. La nuit et **C’est trop** passent avant tout.

- **Je travaille** dit pendant le temps libre termine le temps libre et commence tout de suite ; le temps libre dit après **Je travaille** y met fin pour de bon, et revenir du temps libre ramène vos heures, pas le travail que vous aviez dit avant.
- Un repas que vous commencez se glisse dedans : pendant ce repas, **Je travaille** n’est pas proposé (cela ne changerait rien avant la fin du repas), et **Temps libre** dit qu’il commence après le repas.
- **Je travaille** jusqu’à la fin de ce moment passe par-dessus un repas habituel et un temps pour vous ; pendant une heure, deux ou jusqu’à ce soir, il s’arrête devant eux, et reprend après eux.
- Le temps libre dit après **Travail fini pour aujourd’hui** revient à la journée close.

Chaque règle a son test dans le code de Sioul, et les notes des développeurs les gardent dans un seul tableau ([docs/pauses.md](https://sioul.aurelienpierre.com/dev/pauses.html#what-you-say-and-what-comes-first)).

## Le temps libre {#free-time}

Dites **Temps libre** dans la carte **Maintenant** : le moment présent devient des loisirs, quelle que soit l’heure, jusqu’à ce que vous en reveniez.

- **Qui vous joint** : les appels et les messages de vos expéditeurs sûrs, leurs courriels affichés sans notification, et les personnes qui passent toujours. **Rien du tout** tient même vos expéditeurs sûrs à l’écart : cette fois-ci, dans la première ligne de la carte tant que le temps libre dure ; à chaque fois, dans Paramètres ▸ Ce qui vous joint ▸ **« Ne pas déranger » se met tout seul**. Les rappels de prises, les codes demandés et les avis de vos repas, de vos siestes et de votre nuit viennent toujours : le temps libre met au repos votre travail, pas vos repas ni votre sommeil. Ce qui attend, et ce qui vient quand même : [Ce qui vous joint, par moment](notifications.md#by-time).
- **Ce qui est proposé** : la page Tâches affiche « Temps libre » et, sous « Si vous voulez : », vos propres loisirs, dans l’ordre où vous les avez créés, huit au plus. Rien à finir, pas d’étape suivante, pas de minuteur. Le mouvement et l’exercice en font partie, sauf si vous désactivez **Proposer le mouvement et l’exercice** dans [Paramètres ▸ Pauses](settings.md#pauses) ; avec **Des journées égales** (pour une maladie qui limite votre énergie), ils n’en font pas partie, sauf si vous les activez.
- **Une séance de concentration** en cours s’arrête quand vous appuyez, et compte ; Sioul propose une ligne sur où vous en êtes.
- **La nuit d’abord** : le temps libre finit tout seul quand votre nuit commence (ou à minuit, sans nuit réglée), et une sieste pendant ce temps reste une sieste.
- **Tant qu’il dure**, le plan dispose déjà la journée comme si vous reveniez maintenant, la fin du travail décalée.

Dans la même carte, **Je mange** commence un repas maintenant, quelle que soit l’heure, par-dessus le temps libre tant qu’il dure : [Je mange maintenant](health.md#im-eating-now).

### La fin de la journée de travail {#the-end-of-the-work-day}

Quand le temps libre prend une part de vos heures de travail, la fin du travail du jour se décale d’autant, et Sioul le dit une fois, à votre retour : « Aujourd’hui, le travail va jusqu’à 19:00. » Ensuite :

- **D’autant qu’il a pris** : le temps de travail que le temps libre a pris, compté comme le plan compte la place, sans les repas, les siestes et les événements qui s’y trouvent. Le temps libre pris hors de vos heures de travail ne décale rien ; deux dans une journée s’additionnent.
- **Jamais au-delà** d’une heure avant de vous préparer à dormir, de votre fin du travail au plus tard (deux heures après votre fin habituelle, sauf si vous réglez **Fin du travail au plus tard** dans [Paramètres ▸ Pauses](settings.md#pauses)), de la place qu’il faut au temps pour vous du soir avant la nuit, ou de minuit. Elle contourne les événements, les repas et les heures de démarches du soir.
- **Seulement des étapes légères** après votre fin habituelle ; la journée ne tient pas plus qu’avant : ce qui n’y tient plus va aux jours suivants, comme le plan le place toujours.
- **Garder ma fin habituelle**, à côté de cette phrase ou dans la première ligne de la carte, laisse la fin où elle était, sans raison demandée : « Le travail finit à 17:00, comme d’habitude. » Désactivez **La fin du travail se décale** dans les paramètres pour qu’il en soit toujours ainsi.
- **Sioul y met fin** : à la fin décalée, le travail se repose, comme après toute journée de travail. **Travail fini pour aujourd’hui** y met fin plus tôt, comme n’importe quel jour.
- Rien n’est compté : pas d’heures dues, pas de compte à rebours, aucun relevé de vos pauses.

## C’est trop {#pause}

### La préparer un jour calme {#set-it-up-on-a-calm-day}

Dans [Paramètres ▸ Pauses](settings.md#pauses), prenez votre temps :

- **Ce qui vous aide** : avec vos mots, une chose par ligne. Une ligne avec un lien ou le chemin d’un fichier l’ouvre depuis la pause : une playlist, un dossier de photos, la page d’une application.
- **Une ligne pour la pause** : une ligne à vous, montrée à l’écran.
- **Enregistrements pour se reposer** : le dossier de vos notes dont Sons propose les enregistrements sous **Vos enregistrements**, écrit Dossier/Sous-dossier ; laissé vide, un dossier nommé « sons ».
- **Guide de respiration** : désactivé, sauf si vous l’activez ; c’est alors une forme lente pour respirer avec elle, montrée seulement quand vous la touchez, l’expiration plus longue que l’inspiration, au rythme que vous réglez dans **Respirations par minute** (six, tant que vous ne le changez pas ; de trois à dix).
- **Au retour** : le reste de la journée allégé (comme un jour de brume), plus de travail ce jour-là, ou comme prévu.
- **Numéros pour** : le pays dont le numéro d’urgence et la ligne d’écoute s’affichent quand tout est en attente ; sauf choix de votre part, le pays de vos numéros de téléphone.
- **Essayer l’écran « Tout est en attente »** le montre tel qu’il sera. Rien n’est mis en attente.

**Ce qui vient pendant une pause** se règle dans Ce qui vous joint : les médicaments, les alarmes de vos événements et, sur un téléphone, les rappels de Sioul avant eux, les codes demandés, et les appels et les messages des personnes qui passent toujours ; le reste attend votre retour. Sur un ordinateur, seul ce qui est à faire vient alors ([Ce qui vous joint](notifications.md#to-know-or-to-do)) : l’agenda montre le reste. Le tableau **Ce qui vient quand, en détail**, dans Paramètres ▸ [Ce qui vous joint](notifications.md#by-time), le dit dans sa colonne **En pause** ; là, une exception, **Quoi** les médicaments, **Plus tard** à la Pause, fait attendre les rappels de médicaments jusqu’à votre retour, rappelés une fois à ce moment-là ([Médicaments](notifications.md#doses)).

### Appuyer {#press-it}

**C’est trop** ne demande rien. C’est la main ouverte tout au bout de la ligne d’état, à part de tout le reste, un trait fin de chaque côté pour qu’elle ne soit jamais collée aux boutons de la fenêtre ; sur un clavier qui en a une, la touche Pause fait de même ; sur un ordinateur, le menu de la zone de notification l’a aussi. Tout ce que Sioul affiche est mis en attente, sur tous vos appareils : rien de nouveau à l’écran, aucune notification, sauf les rappels de prises (si vous ne l’avez pas réglé autrement), les alarmes de vos événements (et sur un téléphone leurs rappels), les codes demandés, et les appels et les messages des personnes qui passent toujours ([Ce qui vous joint, par moment](notifications.md#by-time)). Le temps libre, s’il était en cours, prend fin. Une séance de concentration en cours s’arrête, et compte. La fin du travail du jour reste la fin habituelle, même si le temps libre l’avait décalée : le travail des heures en attente va aux jours suivants, jamais sur votre soirée. Le téléphone lui-même reste libre : appels, autres applications, appels d’urgence.

Sur Android, **C’est trop** est aussi parmi les réglages rapides, et dans un appui long sur l’icône de Sioul : tous deux ouvrent Sioul sur son écran, et n’y mettent jamais fin. Sur un appareil verrouillé, le réglage rapide demande d’abord de le déverrouiller.

### L’écran {#the-screen}

La fenêtre de Sioul est couverte de quelques lignes : « Tout est en attente. Sioul garde tout en attente : courriels, tâches, messages. Rien de nouveau ne s’affichera ici avant votre retour. D’ici là, Sioul ne vous demande rien. » Tant que les rappels de prises viennent, une ligne le dit : « Les rappels de prises viennent toujours. » En dessous : votre ligne, **Ce qui vous aide** (votre liste, repliée tant que vous ne l’ouvrez pas), le guide de respiration si vous l’avez activé, et une ligne discrète avec le numéro d’urgence et la ligne d’écoute de votre pays, un appui pour appeler chacun ; **Autres numéros** déplie le reste. Un seul bouton, **Revenir** : pas de code, pas de question.

### Le retour {#coming-back}

« Vous êtes de retour. Rien n’a été perdu. » Le reste de la journée est comme vous l’avez choisi dans les réglages :

- **Allégé, comme un jour de brume**, sauf autre choix : aujourd’hui ne tient pas plus qu’un jour de brume ([Comment est aujourd’hui ?](tasks.md#how-is-today)), moins de place et une étape lourde au plus. « Le reste de la journée est allégé. », tant que le travail du jour n’est pas fini.
- **Plus de travail aujourd’hui** : la journée de travail se clôt, comme avec **Travail fini pour aujourd’hui**. « Le travail attend jusqu’à demain à 09:00. »
- **Comme prévu** : rien ne change.

Quand demain est un jour travaillé, « Demain peut aussi être plus léger. », avec **Alléger demain**, qui rend demain plus léger, comme un jour de brume ; ne rien faire ne change rien. **Continuer** montre Sioul de nouveau. Ce qui attendait revient doucement : le Porche ouvre à vos prochaines heures de démarches (sinon vos prochaines heures de travail, sinon demain matin), ou quand vous l’ouvrez. Rien ne demande ce qui s’est passé, rien ne le note, et **Journée finie, avant de dormir** n’en parle pas.

Pendant dix secondes, la ligne d’état propose **Annuler** : comme si **C’est trop** n’avait pas été pressé.

Sioul ne garde que le début et la fin de la dernière pause ; **Oublier la dernière pause**, dans les paramètres, retire même cela.

## Les distinguer {#telling-them-apart}

| | Temps libre | C’est trop |
|---|---|---|
| Pour | un bon moment que vous choisissez | un moment de trop |
| Qui vous joint | vos expéditeurs sûrs et les personnes qui passent toujours, ou ces dernières seulement | les appels et les messages des personnes qui passent toujours ; les rappels de médicaments, les alarmes de vos événements et les codes demandés |
| La fenêtre | comme d’habitude, les loisirs en vue | couverte, quelques lignes |
| Le travail | la fin de la journée se décale, dans des limites | va aux jours suivants, jamais sur la soirée |
| Ensuite | du travail jusqu’à la fin décalée, des étapes légères seulement après la fin habituelle | le reste de la journée allégé, clos ou comme prévu ; demain allégé si vous le demandez |
| Ce qui est demandé | rien ; une touche garde votre fin habituelle | rien |

Depuis le temps libre, **Garder ma fin habituelle** en fait une pause qui ne décale rien : lancée à un mauvais moment, elle ne vous coûte jamais une soirée.

## Les notifications et « Ne pas déranger » {#do-not-disturb-on-every-device}

<span id="silencing-the-phone-and-the-computer"></span>Pendant une pause et le temps libre, les notifications de Sioul attendent sur tous vos appareils, et chaque appareil se met en silence autant que son système le permet. Ce qui attend et ce qui vient quand même : les colonnes **En pause** et **Temps libre** de Ce qui vient quand, en détail, dans [Ce qui vous joint](notifications.md#by-time) ; ce que fait chaque téléphone et chaque ordinateur : [Ne pas déranger sur tous vos appareils](notifications.md#what-each-system-does).

## Ce que Sioul ne fait pas {#what-sioul-does-not-do}

- Il n’envoie rien : ni message, ni appel, ni position, à personne.
- Il ne vous surveille pas et ne peut pas savoir comment vous allez : rien ne lance une pause, sinon votre appui.
- Ce n’est ni un outil médical ni un service d’urgence. En danger, appelez le numéro d’urgence de votre pays ; l’écran de la pause l’affiche.

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

- Le stress aigu rétrécit la mémoire de travail et la souplesse (Shields, Sazma & Yonelinas 2016), et une bonne part de ce qui est dit s’oublie aussitôt (Kessels 2003). Alors la pause se prépare à l’avance et tient en un appui : elle ne demande rien, ne montre rien de nouveau, et dit quelques phrases littérales.
- Essayer de se détendre sous la charge augmente l’activation (Wegner, Broome & Blumberg 1997) : rien ne vous dit donc de vous calmer. Le débriefing en une séance n’a aidé personne (Rose et al. 2002) : rien ne demande donc ce qui s’est passé. Aucune étude n’a testé un bouton de pause.
- **C’est trop**, ce sont vos propres mots pour le moment, comme **Je mange** : aucune affirmation de Sioul sur vous, rien de médical, rien sur une aide qui viendrait. Des mots comme « urgence » ou « SOS » font penser à un service d’urgence, ce que Sioul n’est pas ([la recherche](https://sioul.aurelienpierre.com/dev/research/emergency-pause.html), P28), et mettre un sentiment en mots est en soi une façon connue de l’apaiser (l’étiquetage des émotions : Lieberman et al. 2007 ; Torre & Lieberman 2018). Jusqu’au 15 décembre 2026, il s’appelait « Pause », qui se lisait comme une pause café.
- **Des noms, des places et des aspects différents** les distinguent (Norman 1981, sur les erreurs de mode) : le temps libre dans la carte, C’est trop toujours en vue, à la même place.
- **Une seule porte, l’état sur sa face.** Une barre qui dit à quoi sert maintenant, et ce qui vous joint seulement quand ce n’est pas comme d’habitude, garde l’état en vue (la première et la huitième heuristique de Nielsen) ; tout ce que vous pouvez dire de maintenant est derrière elle, et son chemin du retour aussi. Le prix est un second appui : des choix cachés servent moins et se trouvent plus lentement sur les sites web (Pernice & Budiu 2016) ; vous les utilisez chaque jour, et **C’est trop** reste hors de toute carte. Le dernier choix qui remplace le précédent, et des fins choisies d’avance (« Pendant 1 heure », « Jusqu’à ce soir »), c’est ainsi que fonctionnent les modes Concentration d’Apple.
- Avoir la main sur son temps de travail améliore l’équilibre entre le travail et le reste de la vie (Nijp et al. 2012), et le beau temps n’a amélioré l’humeur que chez ceux qui ont passé plus d’une demi-heure dehors (Keller et al. 2005). Alors le temps libre tient en un appui, et la journée de travail peut finir plus tard d’autant, jamais jusque dans la préparation au sommeil.

Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 32 et 33, et dans les notes sur [la pause](https://sioul.aurelienpierre.com/dev/research/emergency-pause.html) et [le temps libre](https://sioul.aurelienpierre.com/dev/research/global-pause.html) (en anglais).

## Comparé à d’autres applications {#compared-with-other-apps}

Le mode Concentration d’iOS et le mode Sans distractions d’Android filtrent des personnes et des applications, selon un horaire ou pour un moment, et ne savent rien de votre plan de travail. Les Flexible Hours de Motion et le Replan de Structured replacent les tâches du jour dans les heures qui restent. Tiimo montre la journée en ligne du temps, pour les personnes neurodivergentes, avec un minuteur. Aucun n’a été trouvé qui mette le travail en pause et repousse la fin de la journée de travail de la durée de la pause. Aucune étude publiée sur l’effet de ces fonctions n’a été trouvée, pas plus que sur celle de Sioul.

En octobre 2026, d’après les pages de chaque produit, certaines lues à travers d’autres guides ou avis ([la recherche, en anglais](https://sioul.aurelienpierre.com/dev/research/global-pause.html), §6.1).
