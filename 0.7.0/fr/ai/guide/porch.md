
# Le Porche {#the-porch}

## En bref {#in-short}

Le Porche est l’endroit où les nouveaux courriels de toutes vos adresses attendent que vous regardiez. Avant que rien ne s’affiche, Sioul vérifie chaque courriel, authentique ou falsifié, et le range dans une file selon qui l’a écrit et à quoi il sert : les personnes que vous connaissez, quelqu’un de nouveau en attente de votre accord, un projet, les infolettres, ce qui est mis de côté. Il ouvre aux heures que vous choisissez et reste silencieux en dehors, tandis que les codes et les liens que vous venez de demander à un site arrivent tout de suite. Chaque nouveauté est une ligne que vous pouvez marquer comme lue ou écarter, sur tous vos appareils à la fois. Rien n’est compté devant vous, et rien n’est supprimé.

<figure markdown="span">
  [![Le Porche aux heures de travail. En haut, le bouton Montrer tous les courriels ici, maintenant, et à droite « Ouvert jusqu’à 17:00. », son ? et ses réglages ; puis ses sections, chacune un intitulé dans la couleur d’accent, sa flèche avant ses mots et son « ? » après eux, ses lignes sur une même surface : Tout de suite, un lien de confirmation et un code d’expéditeurs vérifiés, chacun avec son bouclier, le code avec Copier ; les courriels d’un projet, Médiathèque des Fougères — site web, deux courriels ; De vous-même, un ; De personnes que vous connaissez, deux ; puis l’intitulé Sites ; chaque courriel avec qui l’a envoyé, son objet et son heure, puis une coche (Marquer comme lu), ✕ (Écarter) et, pour un courriel, son ⋮.](../assets/screens/fr/porch.png){ loading=lazy }](../assets/screens/fr/porch.png "Ouvrir l’image en grand")
  <figcaption>Les codes en haut, puis chaque section, une ligne par nouveauté.</figcaption>
</figure>

## Protégé par défaut {#what-is-protected}

Sans rien régler :

- **Chaque courriel est vérifié avant de s’afficher.** Un courriel falsifié est mis de côté d’abord, quoi que disent vos listes, même s’il prétend venir de quelqu’un que vous avez marqué sûr. De même pour un courriel qui emprunte le nom d’une banque ou d’un service public, sauf s’il vient de quelqu’un que vous connaissez : ses courriels gardent le nom qu’ils utilisent, une fois prouvé que ce sont les siens ([Les files](#the-lanes)).
- **Le premier courriel d’un inconnu attend votre accord** avant de vous joindre. Un courriel dont rien ne prouve qu’il vient de son adresse est traité comme celui d’un inconnu, quelle que soit l’adresse qu’il affiche ([Laisser entrer quelqu’un](#letting-someone-in)).
- **Un faux courriel « votre code » est mis de côté**, et le code d’un expéditeur seulement non vérifié arrive avec un avertissement ([Les codes et les liens](#codes-and-links-come-at-once)).
- **Les avis sur les indésirables ne touchent jamais les personnes que vous connaissez**, vos codes ni les courriels de vos projets ([Les indésirables, et votre propre filtre](#spam-and-your-own-filter)).
- **Rien n’est supprimé, et fermer le Porche ne marque rien comme lu** ([Terminé pour l’instant](#done-for-now)). Les expéditeurs que vous avez bloqués n’apparaissent jamais.

## Quand il ouvre {#when-it-opens}

- **À vos heures** (vos heures de travail et vos heures pour vos démarches ; les loisirs ne l’ouvrent jamais), le ⚙ en haut du Porche dit jusqu’à quand, au survol et à un lecteur d’écran : « Ouvert jusqu’à 17:00. » à vos heures de travail, « Temps des démarches jusqu’à 12:00 : organismes, factures, courriers. » à vos heures pour vos démarches. Puis il montre ce qui est arrivé, réparti en files.
- **En dehors de vos heures**, la porte de la ligne d’état dit à quoi sert le moment, et jusqu’à quand (« Loisirs jusqu’à 19:30 » ; le Porche ne le redit plus), et le Porche ne montre que ce qui peut vous joindre à ce moment-là : les codes que vous avez demandés, ce que vous vous envoyez, et les courriels des cercles que vous laissez venir à ce moment (les personnes qui passent toujours et vos expéditeurs sûrs, sauf si vous l’avez changé). Du reste de vos courriels, rien : aucun nombre, aucun nom. Vos prises du jour s’affichent quand même (plus bas). **Montrer tous les courriels ici, maintenant** reste possible, discrètement ([plus bas](#real-time)). D’ici là, ce qui arrive est vérifié et trié.
- **Après une pause**, le Porche se repose jusqu’à vos prochaines heures pour vos démarches (sinon vos prochaines heures de travail, sinon le lendemain matin) : il dit quand il ouvre, et ne montre d’ici là que les codes que vous avez demandés, sauf si vous appuyez sur **Montrer tous les courriels ici, maintenant** ([Les pauses](pauses.md#coming-back)).
- **Sans aucune heure réglée**, le Porche est toujours ouvert.

Quels courriels viennent quand dépend de qui écrit, comme le dit le choix de chaque cercle (les personnes qui passent toujours, vos expéditeurs sûrs, vos contacts, les restreints, tous les autres ; les bloqués jamais), et de ce à quoi sert chaque adresse : travail, vos démarches, loisirs. Voir [Ce qui vous joint, et quand](notifications.md#by-person) et [Les heures](hours.md).

Pendant tout ce temps, les courriels continuent d’arriver en arrière-plan. Le Porche décide seulement quand ils sont montrés, et quand ils sont dits ([plus bas](#new-mail-told-at-its-times)).

## Les codes et les liens arrivent tout de suite {#codes-and-links-come-at-once}

Les codes à usage unique, les mots de passe temporaires, les réinitialisations de mot de passe, les liens de connexion et les liens pour confirmer une adresse viennent de quelque chose que vous venez de demander à un site, et ils expirent. Sioul les montre donc tout de suite, à n’importe quelle heure, même quand ils viennent d’une adresse automatique de site (no-reply…), et les annonce tout de suite, sommeil compris : aucun réglage n’en retient un, par courriel comme par SMS, sur votre téléphone comme sur vos ordinateurs. Sur votre téléphone, un code par courriel arrive quand Sioul y relève vos courriels : en arrière-plan toutes les quinze minutes au plus, plus tôt quand Sioul est ouvert ; avec **Relever les courriels toutes les deux minutes après un déverrouillage, pour un code attendu** activé (Paramètres ▸ Appareils ▸ la carte de ce téléphone ▸ « Ne pas déranger » sur ce téléphone ; désactivé tant que vous ne l’activez pas, car il coûte de la batterie et des données), toutes les deux minutes pendant les dix minutes qui suivent son déverrouillage, tant que vous vous en servez ; la notification de votre application de courriel peut arriver avant. Un code envoyé par SMS dans une conversation dont Sioul retient déjà la notification (un SMS plus ancien du même expéditeur, qui attend son moment) arrive aussi : tant que vous vous servez de votre téléphone, Sioul regarde à nouveau ce qu’il retient quand un SMS arrive, quand vous le déverrouillez et une fois par minute (depuis Android 11 ; sur Android 9 et 10, il attend avec sa conversation). Un code envoyé par un numéro que vous avez bloqué est retenu comme chacun de ses SMS, quoi qu’il dise. Chaque code s’affiche :

- sur un ordinateur, une seule notification, sans son, avec le code, un bouton pour le copier (sous Linux), et sa durée de validité ; un clic dessus ouvre son courriel ; elle reste jusqu’à ce que le code soit copié, expire ou que son courriel soit lu ;
- sur Android, une notification à faire, avec **Copier le code** et **Ouvrir le courriel** ; sur l’écran verrouillé, son titre seul, jamais le code, quel que soit le réglage du téléphone, et **Copier le code** seulement une fois le téléphone déverrouillé ; elle s’en va une fois le code copié, expiré ou son courriel lu ;
- sa ligne en haut du Porche, dans **Tout de suite**, avec **Copier** ; sur Android, sur la carte de Sioul sur votre écran d’accueil aussi ;
- **un code par SMS** arrive sur votre téléphone comme votre application de SMS le montre, tout de suite, qui que soit l’expéditeur, un numéro court compris ; quand l’un des modes « Ne pas déranger » de Sioul rend cette application silencieuse (votre sommeil, une pause, le temps libre, le « Ne pas déranger » de Sioul), Sioul sonne une fois avec une notification à lui, avec le code et **Copier le code**, l’écran verrouillé ne montrant que l’expéditeur (une fois toutes les deux minutes pour le même expéditeur : les suivantes arrivent sans son, dans le volet des notifications) ; sous le seul mode « Ne pas déranger » de votre téléphone, rien de Sioul ne sonne. Chacun de vos ordinateurs dit tout de suite qu’un code est arrivé sur votre téléphone ; sa notification ne porte pas le code, mais quand vos SMS vont sur vos ordinateurs, le texte lui-même arrive plus tard sur la page SMS (trois heures plus tard depuis Android 16).

Rien d’autre ne s’ouvre avec. Une fois expiré, le code est masqué, et le courriel va dans sa file. Il expire quand le courriel le dit, sinon quand son type expire d’habitude : un code après 30 minutes, un lien de connexion après une heure, une réinitialisation de mot de passe après deux heures, un lien pour confirmer une adresse après un jour, un mot de passe temporaire après une semaine.

Beaucoup de sites envoient leurs codes et leurs liens par les mêmes services que leurs infolettres, avec les mêmes en-têtes. Ils arrivent quand même tout de suite. Sioul cherche le code dans leur objet et en haut de leur texte, là où un site met ce que vous avez demandé : l’article d’une infolettre sur les mots de passe reste une infolettre.

Les faux courriels « votre code » sont une ruse d’hameçonnage courante. Un courriel falsifié est mis de côté, même quand il porte les en-têtes d’une infolettre ; de même celui dont le nom se réclame d’une marque à laquelle son adresse n’appartient pas. L’un comme l’autre dit tout de suite qu’un code est arrivé, de son adresse, jamais le code : ouvrez-le dans Usurpations seulement si vous venez d’en demander un à ce site. Celui d’un expéditeur seulement *non vérifié* arrive quand même, avec un avertissement : ne vous en servez que si vous venez de le demander à ce site.

## Les nouveaux courriels, dits à leurs heures {#new-mail-told-at-its-times}

Quand arrivent, à une adresse faite pour le moment présent, des courriels que vos cercles laissent passer maintenant, une seule notification discrète les dit, pour tout le lot : « Deux courriels », et les premiers expéditeurs avec leur objet : « Nimbus Hosting, Votre facture · Alice, Dîner vendredi ». Chaque courriel qu’elle nomme, trois au plus, a son bouton, qui ouvre ce courriel (« Ouvrir » quand elle n’en nomme qu’un) ; un clic sur la notification, ou un appui sur un téléphone, ouvre le premier. Sous Windows, elle vient de l’icône de Sioul dans la zone de notification, sans ces boutons, et un clic ouvre le premier courriel ; sous macOS, elle n’a pas de bouton, et un clic fait venir Sioul devant. Sur un ordinateur, elle s’en va après quelques minutes, et ne vient que quand vous êtes à l’ordinateur, jamais pendant une pause ou « Ne pas déranger » : le Porche garde les courriels ([Ce qui vous joint](notifications.md#to-know-or-to-do)).

- **Ce qui attendait** (les courriels arrivés hors des heures de leur cercle, pendant votre sommeil ou une pause, ou à une adresse faite pour un autre moment : le courriel d’un collègue sûr à votre adresse de travail, le soir, s’affiche sur le Porche, sans notification) est dit une fois, quand son heure vient : « Le Porche ouvre : trois courriels vous attendent. » Les courriels arrivés pendant que votre appareil était éteint ou ne relevait rien, relevés ensuite, sont dits de même, jamais comme nouveaux.
- **Jamais** pour les codes (ils ont la leur, plus haut), les courriels mis de côté, ce que votre propre filtre à indésirables a signalé ou déplacé (cela attend dans **Indésirables**, [plus bas](#spam-and-your-own-filter)), les expéditeurs bloqués, vos adresses moins importantes, ce que vous vous envoyez, les infolettres sauf si vous les incluez, ni les courriels déjà lus ailleurs. Rien pendant le sommeil ni une pause.
- **Sans son**, sauf sur un téléphone pour un lot qui contient quelqu’un qui passe toujours, pendant que le « Ne pas déranger » de Sioul tient. Avec un téléphone et un ordinateur, seul celui dont vous vous êtes servi en dernier le dit (une fois que vous avez dit [à quoi sert chaque appareil](hours.md#what-each-device-is-for), ce qui n’est pas pour lui attend, et arrive sur un appareil fait pour cela dès que vous le prenez), et l’autre ne redit pas ce qu’il a dit, une fois que votre partage l’a apporté : un courriel dit sur l’un juste avant que l’autre le relève peut encore venir sur les deux. Sur l’écran verrouillé d’Android, la notification dit combien de courriels sont arrivés, pas qui a écrit.

Paramètres ▸ Ce qui vous joint, comme exceptions des avis de Sioul : les nouveaux courriels sont dits sauf si une exception dit **Les nouveaux courriels : jamais dits**, et les infolettres ne le sont pas sauf si une dit **Les infolettres et listes de diffusion : dites comme les autres courriels** ([Vos exceptions](notifications.md#your-exceptions)).

## Les files {#the-lanes}

Chaque courriel va dans la première file qui le prend, dans cet ordre. Trois d’entre elles n’apparaissent qu’une fois quelque chose mis en place, comme leur ligne le dit.

| File | Ce qu’elle contient |
|---|---|
| **Usurpations** | Les courriels qui ne viennent pas de qui ils disent : leur propre domaine dit ne pas les avoir envoyés, ou ils prennent le nom d’une marque, d’un service public, de votre hébergeur de courriel ou de votre propre domaine depuis ailleurs ([plus bas](#forged-mail)). Repliée, jamais comptée, jamais annoncée. Rien n’est supprimé. |
| **Indésirables** | Le courriel d’un inconnu que votre fournisseur dit indésirable, ce que votre propre filtre à indésirables a signalé ou déplacé dans le dossier Indésirables, et les expéditeurs bloqués ([plus bas](#spam-and-your-own-filter)). Une seule section, repliée vers le bas, sans compte, jamais de notification. Rien n’est supprimé. Le sujet d’une ligne indésirable est barré ; une ligne dont votre filtre doute seulement garde son mot. Pas de boutons : si l’un n’est pas indésirable, **Légitime** dans son menu (⋮) le remet dans sa file pour de bon, sur chaque appareil. |
| **Hostile, mis de côté** | Seulement pour une adresse que vous protégez contre le harcèlement ([plus bas](#a-public-address-protected)) : insultes, harcèlement, menaces. Leurs mots restent cachés. |
| **Tout de suite** | Les codes et les liens que vous venez de demander à un site, vus plus haut. |
| **Une file par projet** | Les courriels qui correspondent aux règles du projet, ou qui répondent dans une conversation du projet de la part de quelqu’un de cette conversation. De la part de quelqu’un d’autre, une telle réponse garde sa propre file, et pourquoi elle est ici dit « cite une conversation du projet … ». Voir [Les projets](projects.md). |
| **Votre adresse publique** | Seulement pour une adresse que vous protégez : les courriels de personnes que vous n’avez pas laissées entrer, lus d’abord et triés par sujet, le travail en premier. |
| **Comptes moins importants** | Seulement une fois une adresse classée sous les autres ([plus bas](#some-addresses-first-others-last)) : ses courriels, comme les réseaux sociaux ou les notifications que vous lisez de temps en temps, repliés en bas. |
| **Rangé : infolettres et notifications** | Listes de diffusion, infolettres et expéditeurs automatiques (no-reply…). Repliée. |
| **Nouveaux expéditeurs, en attente de votre accord** | Un inconnu : dans aucun de vos carnets d’adresses et sur aucune liste. Aussi tout courriel dont rien ne prouve qu’il vient de l’adresse qu’il affiche. Vous le laissez entrer, ou non. |
| **De personnes que vous connaissez** | Les personnes de vos carnets d’adresses, celles que vous avez laissées entrer, et celles qui sont sur une liste, par leur propre adresse ou par leur domaine : mettre un domaine sur une liste était votre choix, alors ses expéditeurs passent sans attendre votre accord et arrivent aux heures que dit cette liste, une fois prouvé que leur courriel vient bien de ce domaine (sa signature ou sa vérification DMARC) ; sans cette preuve, il attend votre accord. |

**Les expéditeurs que vous avez bloqués** n’apparaissent jamais sur le Porche : leurs courriels sont mis de côté pour de bon, jamais montrés, jamais comptés et jamais dits. Rien n’est supprimé.

Les courriels que vous vous envoyez vous-même, d’une de vos adresses à une autre (un fichier envoyé depuis votre téléphone), viennent dans leur propre section, **De vous-même**, à toute heure, sans jamais passer par le filtre d’accueil, quand ils sont vérifiés : falsifier votre propre adresse est une ruse classique.

Chaque file est une section du Porche, sans rien d’écrit sous son titre. Son **?** dit ce qu’elle contient et comment les courriels y arrivent ; pressé (ou touché sur un écran tactile), il montre aussi ce qui le change, et où changer le reste.

### Laisser entrer quelqu’un {#letting-someone-in}

Un courriel en attente de votre accord a **Accepter cette adresse** : les courriels suivants de cette personne vont dans « De personnes que vous connaissez ».

Chaque courriel a aussi **Comment cette personne vous joint…**, dans son menu (⋮), une fois ouvert : la fiche de l’expéditeur. D’abord, une ligne dit ce qui décide pour cet expéditeur maintenant : « Sûr, comme le dit le groupe Amis. » Puis **Sa liste** : **Comme le disent ses groupes** (son entrée propre retirée des listes : les groupes de sa fiche décident, sinon le domaine de son adresse), ou l’une des quatre : **Sûr**, **Vos contacts**, **Restreint**, **Bloqué** (mis de côté pour de bon, jamais montré) ; **Passe toujours** ; et ce qui vous joint de sa part à chaque moment. Un expéditeur qui n’est dans aucun de vos carnets d’adresses ni sur aucune liste est un inconnu, du cercle Tous les autres. Les mêmes listes, avec des motifs comme `*@example.org` et des numéros, sont dans Paramètres ▸ Ce qui vous joint ▸ Qui est dans quel cercle, et ce que fait chaque cercle à chaque moment sous Personnes, au-dessus ([Ce qui vous joint](notifications.md#by-person)).

Les courriels falsifiés sont jugés à part : un courriel falsifié est mis de côté quoi que disent les listes, même s’il prétend venir de quelqu’un que vous avez marqué sûr, et pesé comme celui d’un inconnu.

## Les indésirables, et votre propre filtre {#spam-and-your-own-filter}

Seuls les courriels d’un inconnu sont jamais jugés. Qui que ce soit qui les juge, votre fournisseur ou le propre filtre de Sioul, cela ne touche jamais les courriels de quelqu’un que vous connaissez (dans vos carnets d’adresses, sur une liste, accepté), les codes et les liens que vous avez demandés, les courriels d’un projet, ce que vous vous envoyez, ni un courriel dont vous avez dit qu’il n’était pas indésirable, sur aucun de vos appareils. Les courriels falsifiés, les noms empruntés et les expéditeurs bloqués sont mis de côté avant, comme toujours. Un courriel dont les deux vérifications habituelles ont échoué, si bien que rien ne prouve qu’il vient de l’adresse qu’il affiche, compte comme celui d’un inconnu, quelle que soit cette adresse.

- **Le mot de votre fournisseur** : le courriel d’un inconnu que votre fournisseur marque indésirable va dans **Indésirables**, sauf si Sioul a prouvé son expéditeur et que vous avez affaire à son domaine (vous lui avez écrit, il est dans vos carnets d’adresses, vos sites ou vos contrats, vous avez gardé de ses courriels ou dit **Pas indésirable** à l’un d’eux) : ce courriel va dans sa propre file, marqué « Votre fournisseur l’a marqué comme indésirable. », et quand votre fournisseur l’a mis dans son dossier des indésirables, Sioul le ramène à son arrivée, avec **Annuler** ([ce qu’il fait du courriel prouvé](mail.md#your-own-spam-filter)). Sur le Porche, les expéditeurs bloqués et les courriels falsifiés sont mis de côté en premier, quoi que l’on en dise ; ensuite, aucun filtre ne touche à votre propre mot (**Pas indésirable**) ni aux personnes que vous connaissez ; cette preuve l’emporte sur le mot de votre fournisseur ; et le mot de votre fournisseur met de côté le courriel d’un inconnu avant que votre propre filtre soit consulté.
- **Votre propre filtre**, une fois qu’il a appris de vos courriels ([Courriels, Votre filtre à indésirables](mail.md#your-own-spam-filter)), trouve le courriel d’un inconnu **probablement indésirable** (à partir de 95 % sauf si vous le changez), **peut-être indésirable** (à partir de 50 %), ou **probablement pas indésirable**. Ce qu’il fait de chacun, c’est vous qui le choisissez, dans le ⚙ de la page Courriels, sous **Votre filtre à indésirables** :
    - **Déplacer dans les indésirables** : à son arrivée, le courriel va dans le dossier Indésirables de son adresse, sur le serveur ;
    - **Signaler seulement** : il reste où il est, signalé ;
    - **Ne rien faire** : il va dans sa file, comme tout courriel.

    Tant que vous n’avez pas choisi, il signale ce qui est probablement ou peut-être indésirable, et ne fait rien du reste.

Ce qu’il signale ou déplace attend aussi dans **Indésirables**, repliée vers le bas du Porche, sans compte : jamais de notification pour cela, sur aucun appareil, ni sur l’écran d’accueil de votre téléphone. Rien n’y demande votre temps : Sioul apprend de ce que le filtre a retenu tel quel (ce qu’il a déplacé ou trouvé probablement indésirable, comme indésirable ; un peut-être indésirable, pas avant que vous l’ayez dit), et vous n’intervenez que si l’un n’est pas indésirable : **Légitime** dans son menu (⋮) le remet à sa place et l’apprend au filtre.

<figure markdown="span">
  [![Le Porche, plus bas : à gauche, un dernier courriel de quelqu’un que vous connaissez, puis Sites, Argent et Courrier papier, chacun avec un courriel et son bouton (Ouvrir, Ouvrir dans Budgets, Voir le scan), « Rangé : infolettres et notifications », repliée, et « Nouveaux expéditeurs, en attente… » avec un courriel ; puis Indésirables, ouverte, sans compte : trois courriels d’inconnus sans bouton, chacun avec son seul ⋮, « Tirages au sort winners.e… » (« Vous êtes le gagnant du mois ») et « Service des gains » (« Félicitations ! Vous avez gagné une croisière »), leur objet barré, et entre eux « Bonnes affaires impression » (« Cartes de visite, cette semaine seulement »), dans son encre pleine ; sous eux, Usurpations, repliée, et Terminé pour l’instant. Le premier est ouvert à droite, sous son titre « Vous êtes le gagnant du mois » : sur la ligne de l’expéditeur, « Tirages au sort winners.exampl », un bouclier vide, l’état « Indésirable » et le jour de son arrivée ; puis un bandeau encadré, « Ce courriel emprunte le nom example. », qui dit que son nom dit example mais qu’il vient de prize-draws.test, qu’example écrit depuis example.invalid, et « Sioul l’a mis de côté ; rien n’a été supprimé. » ; puis son texte, un bon de 500 EUR à réclamer derrière un lien. Au-dessus, Répondre, Transférer, Archiver et ⋮ ; en dessous, Ajouter, Lier à…, Liens et Supprimer.](../assets/screens/fr/porch-spam.png){ loading=lazy }](../assets/screens/fr/porch-spam.png "Ouvrir l’image en grand")
  <figcaption>Ce que votre propre filtre a signalé ou déplacé.</figcaption>
</figure>

Chaque courriel y a son mot, discret (« probablement indésirable », « peut-être indésirable »), quand sa ligne est assez large, et aucun bouton : son menu (⋮) commence par **Légitime**, **Usurpé** et **Indésirable**. Ouvert, le courriel montre son état après le nom de l’expéditeur (« Indésirable ») ; le ⋮ de sa fiche commence par les trois mêmes, et son en-tête complet les porte en une seule commande, au bout de la ligne de son thème ([Courriel, Légitime, usurpé ou indésirable](mail.md#legitimate-usurped-or-spam)) :

- **Légitime** : de retour dans sa file, pour de bon, sur chaque appareil, et le filtre apprend qu’il n’est pas indésirable ; celui que le filtre a déplacé revient dans la boîte de réception ;
- **Usurpé** : dans le dossier des usurpations de l’adresse ([Les usurpations](#forged-mail)) ; le filtre n’en apprend rien ;
- **Indésirable** : dans le dossier Indésirables, ou gardé là, pour de bon.

Chacun s’annule pendant dix secondes ; le filtre apprend ce que vous avez dit à son prochain apprentissage, votre mot avant le sien. Ce que vous dites sur votre téléphone, votre ordinateur le sait, et inversement. Sioul dit seulement que votre propre filtre l’a jugé, jamais pourquoi. Rien n’est supprimé.

Un courriel que le filtre a déplacé reste ici tant qu’il est dans le dossier Indésirables et que vous n’en avez rien dit ; un courriel qu’il a signalé, deux semaines, même après que vous avez fermé le Porche avec **Terminé pour l’instant**.

## Les usurpations {#forged-mail}

Un courriel est une **usurpation** quand il ne vient pas de qui il dit. Certains le disent par leur propre domaine, qui dit ne pas les avoir envoyés. La plupart non : ils viennent d’une vraie adresse, signée, ailleurs, et seuls leur nom, leur objet ou un domaine écrit dans leur nom se disent votre banque, un service public, une boutique, votre hébergeur de courriel ou vous-même. Sioul lit le nom, ses mots écrits ensemble aussi (« ServiceExemple »), un domaine écrit dedans, et l’étiquette au début de l’objet (« [Exemple] Votre domaine expire ») ; un nom cité plus loin dans un objet ne prétend rien. Quelqu’un que vous connaissez garde le nom qu’il utilise.

Les usurpations attendent dans leur propre file, **Usurpations**, repliée sous Indésirables : jamais annoncées, jamais comptées, rien de supprimé. Leur bouclier ne dit jamais vérifié, même quand leur propre domaine les a signées, puisqu’un usurpateur signe avec son propre domaine ; dans Courriels, elles sont sous **Usurpations**, jamais sous **Tout**. Ouverte, une usurpation montre un bandeau avant son texte, « Ce courriel ne vient pas de Exemple. », avec où la prétention a été lue, d’où il vient vraiment, et les adresses que ce nom utilise vraiment, et **Bloquer** : seulement quand le propre domaine de son expéditeur a prouvé le courriel, pour que vous ne bloquiez jamais le vrai propriétaire d’une adresse que quelqu’un a usurpée. Ses liens disent où ils mènent vraiment quand vous appuyez une première fois, et ne s’ouvrent qu’à la seconde.

La commande de sa fiche dit **Usurpé** ([Courriel, Légitime, usurpé ou indésirable](mail.md#legitimate-usurped-or-spam)) :

- **Légitime** : il retourne dans sa file, ou dans votre boîte de réception, sur tous vos appareils. Quand le propre domaine de son expéditeur a prouvé le courriel, ce domaine passe pour ce nom désormais ; **Annuler** le reprend, de même que **Usurpé** choisi plus tard sur un courriel de ce domaine.
- **Usurpé** : dans le dossier des usurpations de l’adresse, avec **Annuler**.
- **Indésirable** : dans le dossier des indésirables plutôt, et votre filtre l’apprend comme indésirable.

**Son propre dossier.** Les usurpations peuvent aller dans un dossier à elles sur chaque adresse, à l’écart des indésirables. La première fois que vous choisissez **Usurpé** sur l’un de ses courriels, la fiche demande où vont les usurpations de cette adresse : un de vos dossiers, ou un nouveau sous le nom que vous tapez, proposé comme « Usurpations ». Sioul ne le crée jamais de lui-même. Une fois choisi, la fiche le montre et le courriel y va. Le choisir ne déplace rien d’autre de soi-même. Y ranger les usurpations dès leur arrivée est un réglage à part, sur la fiche de l’adresse, désactivé tant que vous ne l’activez pas. Elles ne se rangent que tant que tous vos appareils partagent la partie **Filtre à indésirables**, qui porte ce que vous avez dit sur chacun, et seulement une fois qu’un appareil a lu ce que vous avez dit sur les autres : un courriel que vous avez dit authentique sur votre téléphone ne bouge jamais sur votre ordinateur. Dans la fenêtre, chaque déplacement est dit avec **Annuler** ; ce qui a bougé, là ou en arrière-plan sur votre téléphone, reste deux semaines dans cette file et dans vos courriels sous **Usurpations**, avec le mot « usurpé ». Les courriels qui échouent seulement à la vérification de leur domaine, les listes de diffusion et les réponses à vos propres courriels ne bougent jamais d’eux-mêmes, pas plus que ce qui est déjà dans les indésirables.

**Les marques que Sioul connaît.** Outre votre hébergeur de courriel et vos propres adresses, Sioul connaît les marques et services publics de tous les pays, chacun avec les domaines d’où il écrit vraiment, y compris un domaine à lui comme « .leclerc ». Une marque d’un autre pays que le vôtre signale seulement un courriel. De même un nom plus long sous lequel une marque est connue et qui contient le sien, comme « Apple Inc. ». Un nom qui est aussi un mot courant (« Orange », « Free », « Action », « Visa ») ne compte que seul ou à côté des mots d’un service, si bien que « Café Orange » est le nom de quelqu’un. Un nom qui est aussi un prénom (« Alan », « Lydia ») ne compte jamais seul : qui signe « Lydia » est une personne. Seule une marque de vos pays ou de tout le monde dont Sioul est sûr, par ses propres listes ou par plusieurs sources qui s’accordent, déplace un courriel dans le dossier ; les autres le signalent seulement. Un fournisseur de courriel où chacun peut ouvrir une boîte (Gmail, Orange et environ 2 900 autres) n’est jamais le domaine propre de quelqu’un : un inconnu qui écrit de là n’est jamais pris pour quelqu’un que vous connaissez. Dans Paramètres ▸ Mots, **Noms empruntés**, vous pouvez ajouter une marque, lui donner un autre domaine, en retirer une, ou dire lesquelles signalent seulement un courriel.

**Votre filtre à indésirables n’en apprend jamais rien.** Les courriels de ce dossier sont laissés hors de l’entraînement de votre propre filtre, quel que soit le dossier d’où ils viennent : une usurpation copie les mots du vrai courriel qu’elle imite, et les lui apprendrait comme indésirables.

## Lire un courriel {#reading-a-message}

Un courriel s’ouvre à droite. Avant son texte :

- **qui l’a envoyé**, et jusqu’où son origine est prouvée : le bouclier après le nom ([comment un expéditeur est vérifié](mail.md#how-a-sender-is-checked)) ;
- **à qui**, en copie à qui, quand, l’objet ;
- **pourquoi il est ici**, replié jusqu’à ce que vous le demandiez.

Puis le texte, rendu sûr :

- Les courriels HTML gardent leurs paragraphes, leurs listes, leur texte en gras, leurs liens et leurs images, et leurs tableaux quand ce sont des tableaux. Rien d’autre n’est montré : pas de styles, pas de scripts. Les images qu’un courriel irait chercher sur le réseau attendent que vous le demandiez, et rien ne s’exécute ([Courriels, Lire](mail.md#reading)).
- Les courriels précédents qu’une réponse cite sont repliés sous **Afficher les courriels précédents**. Une signature est atténuée.
- Chaque lien montre son adresse complète sous le courriel avant de s’ouvrir : tant que le pointeur est dessus, ou après un premier toucher sur un écran tactile.
- Les **Pièces jointes** sont repliées, une ligne chacune, avec leur type, leur nom et leur taille. En ouvrir ou en enregistrer une lance d’abord l’antivirus ; si l’ordinateur n’en a pas, Sioul le dit et demande avant d’ouvrir. Android n’en a pas que Sioul puisse appeler : là, Sioul dit que le fichier n’est pas vérifié. Un programme n’est jamais lancé depuis un courriel. Voir [Courriels, Les pièces jointes](mail.md#attachments).

Depuis le courriel : répondre, transférer, archiver, supprimer, et le reste, comme sur la page [Courriels](mail.md). Une infolettre a aussi **Se désabonner** ([Courriels](mail.md#unsubscribing)).

## Terminé pour l’instant {#done-for-now}

**Terminé pour l’instant** ferme le Porche sur ce qu’il a montré. Tout ce qui est plus récent attend sa prochaine ouverture, même les courriels qui ont atteint le serveur plus tôt mais ne sont arrivés ici qu’ensuite.

Fermer le Porche ne dit rien au serveur : aucun courriel n’est marqué comme lu par là. Seule l’ouverture d’un courriel le marque comme lu, comme dans tout logiciel de courriel. Une fois que vous avez dit [à quoi sert chaque appareil](hours.md#what-each-device-is-for), un courriel ouvert sur un appareil qui n’est pas fait pour son adresse est lu ici seulement, comme le dit une ligne au-dessus de son texte : il reste nouveau sur l’appareil fait pour elle.

Une adresse sur laquelle le Porche n’a jamais été fermé ne montre que ses deux dernières semaines. Les courriels plus anciens restent dans [Courriels](mail.md), à leur place.

## Au-dessus des files {#above-the-lanes}

Quand il y a quelque chose, quelques lignes viennent avant les files :

- **Sur un appareil qui ne partage pas encore**, une carte propose de rejoindre vos autres appareils et d’amener ici leurs réglages, leurs comptes et vos heures, avec un bouton par façon de les rejoindre (la connexion de votre Nextcloud, ou le dossier que porte une application de synchronisation) et **Laisser ainsi** (qui arrête de demander). Voir [Le partage](sharing.md#a-new-device-through-your-nextclouds-sign-in).
- **Quand vos heures ne sont pas réglées**, une carte les demande, avec **Régler mes heures** (qui ouvre les Paramètres à cet endroit) et **Laisser ainsi** (qui arrête de demander).
- **Quand votre nuit n’est pas réglée**, une carte dit que rien n’éloigne les notifications pendant que vous dormez, avec **Régler ma nuit** (qui ouvre Paramètres ▸ Heures, là où se règlent les repas et la nuit) et **Laisser ainsi**. Voir [Les heures](hours.md#sleep).
- **Quand le déplacement des listes de Sioul ne s’est pas terminé sur cet appareil**, une carte dit que vos listes restent où elles étaient, avec **Où Sioul garde ses listes** pour réessayer ; et quand des fichiers de votre dossier de notes ont changé depuis que vos listes l’ont quitté, elle les nomme, jusqu’à ce que vous appuyiez sur **Vu**. Voir [Le partage](sharing.md#where-sioul-keeps-its-lists).
- **Les proches que Sioul a ajoutés** d’après ce que nommaient déjà vos agendas et vos papiers, montrés une fois, à vos heures pour vos démarches : qui, et ce qui a nommé chacun. Rien à répondre : ils sont dans Contacts ▸ Proches ([Les contacts](contacts.md#household)).
- **Des fichiers de vos notes effacés en nombre**, sur un appareil qui partage ses notes : combien sont partis, de quels dossiers, quand, et quand ils quittent d’eux-mêmes vos autres appareils, avec **Les remettre**, **Les retirer maintenant** et **Laisser ainsi**. Rien n’est à presser. Dit une fois : une fois montrée, la carte ne revient plus après que vous avez quitté le Porche ; les Paramètres le disent tant que cela dure. Voir [Le partage](sharing.md#notes-and-papers).
- **Les thèmes que Sioul a commencés** d’après les expéditeurs qu’il connaît, la première fois qu’il y a assez de courriels : lesquels, et où les renommer ou les retirer, avec **Laisser ainsi** ([Les courriels, Les thèmes](mail.md#topics)).
- **L’apprentissage de votre filtre à indésirables sur cet appareil** : qu’il apprend de vos courriels pour la première fois, puis combien de temps cela a pris ; ou qu’un apprentissage de plus de 30 minutes a été arrêté, avec **Réessayer**. Chaque carte avec **Laisser ainsi** ([Courriels, Votre filtre à indésirables](mail.md#your-own-spam-filter)).
- **Sur Android, ce que le téléphone n’a pas encore autorisé à Sioul** et dont il a besoin ici (vos SMS, les notifications des autres applications, vos contacts) : chaque chose sur une ligne, avec **Autoriser dans Android…** et **Pas maintenant**, qui range la carte.
- **Sur Android, les notifications des autres applications que Sioul retient** : une ligne, sous la première, dit quelles applications et jusqu’à quand (« Notifications retenues jusqu’à 13:00 : … »), puis lesquelles sont revenues ([Ce qui vous joint](notifications.md#other-apps-on-a-phone)).
- **Où vous en étiez** : la ligne que vous avez laissée quand quelque chose est venu vous interrompre, avec sa tâche, jusqu’à ce que vous appuyiez sur **C’est fait**. Voir [Les tâches](tasks.md#starting-and-stopping).
- **Les médicaments du jour pas encore marqués**, à partir de leur heure, qu’une notification vous les ait rappelés ou non : chacun avec son heure, son nom et **Pris** (plus d’une demi-heure en retard, **Pris…** demande quand vous l’avez pris). Quelles que soient vos heures : un médicament n’est pas un courriel. Chacune reste jusqu’à ce que vous la marquiez, que la journée finisse ou que douze heures soient passées ; pendant votre sommeil, si les médicaments restent silencieux, ils attendent votre réveil. Quand un autre appareil peut en savoir plus, le doute est dit sous le médicament : vérifiez avant de le prendre. Voir [La santé](health.md#reminders).
- **Les médicaments prévus pendant que Sioul était fermé**, ni marqués ni rappelés nulle part : **Pris…** (quand vous l’avez pris) ou **Pas pris**. Un médicament dont le rappel n’a pas pu s’afficher alors que Sioul était ouvert (notifications qui ne marchaient pas) est demandé de la même façon, sous son propre titre. Quand un autre appareil peut en savoir plus, le doute est dit sous le médicament. Voir [La santé](health.md#reminders).

<figure markdown="span">
  [![Une carte en haut du Porche : « Vos heures ne sont pas réglées : travail et démarches arrivent à toute heure. », un ? à sa droite, et deux boutons, « Régler mes heures » et « Laisser ainsi ».](../assets/screens/fr/porch-hours.png){ loading=lazy }](../assets/screens/fr/porch-hours.png "Ouvrir l’image en grand")
  <figcaption>Tant que vos heures ne sont pas réglées, le Porche demande une fois.</figcaption>
</figure>

## Les sections, et ce que vous pouvez faire de chaque ligne {#the-sections}

Après ces cartes, le Porche montre ce qui est arrivé en sections, toutes dessinées de la même façon : leur intitulé, plus grand et dans la couleur d’accent, avec de l’espace au-dessus pour qu’il se détache des lignes en dessous ; la flèche qui la replie avant ses mots ; un **?** juste après eux, qui dit une fois ce qu’elle contient ; ses lignes ensemble sur une même surface. Un clic n’importe où sur la ligne de l’intitulé la replie ; les lecteurs d’écran l’entendent comme un intitulé, pour aller de section en section. Votre façon de les replier est gardée sur cet appareil. Une section sans rien de nouveau ne s’affiche pas du tout. Dans cet ordre :

1. **Tout de suite** : les codes et les liens, quelle que soit l’heure.
2. **Chaque projet**, puis votre adresse publique protégée.
3. **De vous-même**.
4. **De personnes que vous connaissez**.
5. **De votre téléphone** : les appels refusés par Sioul, sur votre téléphone et sur vos autres appareils, chacun à un moment où son auteur peut vous joindre, avec **Répondre par SMS**, et **Rappeler** dans son menu ([Les appels](calls.md#afterwards-on-the-porch)) ; dès que Sioul peut lire l’historique des appels du téléphone, les appels que vous avez manqués et ceux des vôtres qui n’ont pas abouti aussi ([Les appels](calls.md#calls-missed)) ; sur un ordinateur, les SMS et les notifications des autres applications que votre téléphone y envoie, avec **Répondre** là où cela marche ([Ce qui vous joint](notifications.md#messages-on-your-computers)).
6. **Agenda** : deux de vos événements en même temps, ou trop proches pour le temps que vous gardez entre eux, quand le changement de quelqu’un d’autre l’a fait, chacun dit une fois à un moment où son agenda peut vous joindre : **Déplacer le mien** ouvre votre propre événement, **Garder les deux** ne le dit plus, et **Ouvrir « … »**, dans son menu, ouvre chacun des deux ([L’agenda](agenda.md#two-events-at-once)).
7. **Sites** : ce que les sites que vous gardez dans Sioul ont notifié, une ligne par site. Ouvrir le site lit ses nouvelles ([Les sites](sites.md)).
8. **Argent** : ce qui est dû ou attendu dans les deux semaines, l’argent qui entre comme celui qui sort, chacun avec son jour, s’il est prévu, annoncé ou pas encore définitif, et son montant ; ce qui était attendu sans passer sur son compte est dit une fois. **Ouvrir dans Budgets** ([Les budgets](budgets.md)). L’argent du travail seulement à vos heures de travail, et rien pendant votre sommeil. Un paiement qu’un compte ne tiendrait pas vient d’abord, argent du travail ou non, avec ce qui peut le couvrir. Un numéro de facture que deux de vos appareils ont donné en même temps (deux factures sous un même numéro) est dit aussi, en une ligne calme, à vos heures de travail, jusqu’à ce qu’un avoir y réponde. Puis vos déclarations, à vos heures de travail aussi : chaque **Déclaration de chiffre d’affaires** à partir du lendemain de sa période, quand elle peut être faite (« Quatrième trimestre 2026 · au plus tard le lun. 1er févr. »), avec le chiffre d’affaires à déclarer et, en dessous, les cotisations estimées, ou pour une période sans rien d’encaissé, « déclarez 0 € au plus tard le … » (aucune pour les périodes d’avant le début de vos livres) ; tant qu’un paiement dans une autre devise attend ses euros, « au moins » et, en dessous, ce qu’il reste à dire ; et chaque **DES**, pour les services à des entreprises d’autres pays de l’UE, à partir du premier jour du mois suivant (« octobre 2026 · au plus tard le ven. 13 nov. »), avec en dessous les factures qu’elle couvre, « au moins » tant que l’une d’elles est dans une autre devise. Sur ces deux-là, le bouton est **Ouvrir la déclaration** : vos livres pour cette période, où **Déclarée** dit que vous l’avez faite. Dite sur l’un de vos appareils, elle quitte le Porche sur tous. Chacune reste jusqu’à ce que vous la disiez déclarée ou l’écartiez, ou jusqu’à 60 jours après son jour ; rien ne la dit en retard ([La déclaration](budgets.md#the-declaration)).
9. **Courrier papier**, seulement quand une lettre attend ([plus bas](#paper-letters)). Pas pendant votre sommeil.
10. **Rangé**, replié ; **Nouveaux expéditeurs** ; **Comptes moins importants**, replié ; **Indésirables**, replié ; **Usurpations**, repliée ; **Hostile, mis de côté**, replié, pour une adresse que vous protégez.

Chaque ligne dit qui, quoi et quand sur une ligne (deux sur un petit écran), avec son action principale : **Ouvrir**, **Répondre**, **Répondre par SMS**, **Voir le scan**, **Ouvrir dans Budgets**. À côté, deux boutons discrets :

- **Marquer comme lu** : la ligne s’en va, et ce dont elle parle est lu aussi. Un courriel est marqué comme lu ici et sur son serveur, comme le lire le ferait ; un SMS est marqué comme lu sur la page SMS. Les appels et les lettres n’ont pas d’état lu : seulement Écarter.
- **Écarter** : la ligne quitte le Porche, et rien d’autre ne change : le courriel reste non lu dans votre boîte, la lettre attend.

Les deux agissent tout de suite sur tous vos appareils, avec dix secondes pour changer d’avis : **Annuler**, au pied de la liste. Sur un petit écran, les deux sont dans le menu de la ligne, en mots, derrière le **⋮** que montre chaque ligne (un appui long l’ouvre aussi) ; son action principale, comme **Ouvrir** ou **Copier**, reste sur la ligne en mots. Sur un ordinateur, chaque bouton garde sa colonne, pour qu’Écarter soit au même endroit sur chaque ligne, et le menu (**⋮**, un clic droit) contient le reste de ce qui peut être fait, et quelque chose de nouveau fait à partir d’elle, comme une tâche. Un courriel lu ailleurs, sur votre téléphone ou dans un autre logiciel de courriel, quitte le Porche de lui-même ; sa notification aussi, là où Sioul en a montré une.

## Quand Sioul démarre {#when-sioul-starts}

Sioul s'ouvre sur la page que vous aviez en dernier sur cet appareil, avec son onglet et là où vous l'aviez fait défiler ; sur le Porche au tout premier démarrage. Il montre aussitôt le Porche et vos tâches tels que vous les avez vus la dernière fois, pendant qu'il lit ce qui a changé depuis. Ils se mettent à jour sur place en quelques secondes, sans que la liste bouge sous votre doigt. Vous pouvez vous en servir tout de suite : un message s'ouvre depuis là où il est maintenant, et ce que vous marquez comme lu ou écartez s'en va aussitôt et est enregistré dès que le Porche est à jour ; si ce message a été déplacé ou traité sur un autre appareil entre-temps, une ligne le dit et rien n'est fait. Les codes ne sont jamais montrés depuis cette dernière vue. Elle est gardée sur cet appareil seulement, chiffrée comme tout ce que Sioul garde, et jamais partagée.

## Le courrier papier {#paper-letters}

Le courrier papier a sa propre page, **Courrier**, où se règlent son dossier et les deux programmes qui le lisent ([Les papiers et les lettres](papers.md#paper-letters)). D’ici une minute ou deux après son scan, chaque lettre qui attend est aussi une ligne de **Courrier papier** ici, ce qu’elle demande en dessous : la ligne l’ouvre sur la page Courrier, **Voir le scan** ouvre le scan, et son menu fait une tâche pour sa date, met son rendez-vous dans l’agenda, ou la range quand vous en avez fini.

Une lettre quitte le Porche une fois traitée : quand vous la rangez, quand vous écartez sa ligne, ou quand la tâche faite pour elle est faite, par une règle qui vient avec Sioul et que vous pouvez éteindre dans la page Règles ([Papiers, lettres et sites](rules.md#papers-letters-sites)). Elle reste sur la page Courrier, parmi les lettres classées, et l’**Annuler** de la règle la remet en attente. Une date demandée passée n’enlève rien. Les lettres que vous écrivez, brouillons ou envoyées, sont les vôtres et ne viennent jamais sur le Porche.

Sioul sur Android ne lit aucun scan : il montre les lettres lues par votre ordinateur.

## Pourquoi il fonctionne ainsi {#why-it-works-this-way}

- Relever ses courriels trois fois par jour a fait baisser le stress quotidien dans un essai randomisé (Kushlev & Dunn 2015). Regrouper les notifications a aidé l’attention et l’humeur, alors que n’en recevoir aucune rendait les personnes plus anxieuses (Fitz et al. 2019) : ce qui aide, c’est la prévisibilité, pas le silence. Le Porche ouvre donc aux heures que vous choisissez, et dit quand.
- Les personnes interrompues travaillent plus vite, avec plus de stress et de frustration (Mark, Gudith & Klocke 2008), et une notification laissée sans réponse coûte quand même de l’attention (Stothart, Mitchum & Yehnert 2015). Rien ne surgit donc hors des heures que vous choisissez, une seule notification dit tout un lot, et rien ne bouge sous vos yeux quand les courriels arrivent.
- On évite les informations dont on attend qu’elles fassent mal (Sweeny et al. 2010). Ce qu’est un courriel, qui l’a envoyé et à quel point c’est vérifié viennent donc avant son texte.
- Une signature prouve le domaine d’où vient un courriel, jamais le nom qu’il affiche : les grands services de courriel vérifient les deux à part (les règles anti-hameçonnage de Microsoft 365, 2026), et un avertissement sur un courriel usurpé aide sans suffire à lui seul (Hu & Wang 2018). Alors les usurpations sont mises à part et disent pourquoi. Un indésirable qui porte les mots de vrais courriels apprend à un filtre entraîné à dire indésirables de vrais courriels (Nelson et al. 2008). Alors les usurpations vont dans un dossier à elles, et votre filtre à indésirables n’en apprend jamais rien.
- L’hameçonnage emprunte beaucoup de marques, la plupart rarement : 941 marques ont été visées en un trimestre de 2026, la moitié cinq fois ou moins (APWG, 2026). Une courte liste en manque la plupart, et chercher chaque nom qu’une entreprise porte attraperait des mots ordinaires. Alors Sioul livre les marques de tous les pays, chacune avec les domaines d’où elle écrit, rassemblées avant chaque version depuis des sources ouvertes : Wikidata, la liste des marques hameçonnées de Phishpedia, le jeu de données de sites d’hameçonnage de Zenodo (I K A A Putra, 2023, CC BY 4.0), la liste des domaines du secteur public de l’État (DINUM, Licence Ouverte 2.0), les listes d’avertissement de MISP et les enregistrements DNS publics. Il cherche les noms sous lesquels une marque signe, et ses noms plus longs qui en contiennent un (« Apple Inc. »), jamais tous ses alias (une description ou une expression courante attraperait des courriels ordinaires), et un domaine qu’une seule source donne ne compte jamais.
- 78 % des adultes autistes évitent le téléphone quand ils le peuvent (Doherty et al. 2022), et les personnes angoissées par les démarches le trouvent le canal le plus dur (Holkar, Evans & Langston 2018). Un appel que Sioul a refusé attend donc ici, à un moment où son auteur peut vous joindre, avec **Répondre par SMS** d’abord.
- On regarde moins ses comptes quand ça va mal (Olafsson & Pagel 2017), et des alertes venues sans être demandées ont réduit d’un quart les frais de découvert, quand une invitation à s’y inscrire n’a rien réduit (Caflisch et al. 2018 ; FCA 2018). Un paiement qu’un compte ne tiendrait pas vient donc sans être demandé, en tête d’Argent, avec ce qui peut le couvrir.
- L’URSSAF demande une déclaration chaque mois ou chaque trimestre, pour un jour qu’elle décale après un week-end, même quand rien n’a été encaissé (autoentrepreneur.urssaf.fr), et une déclaration des services aux entreprises de l’UE est due au plus tard le dixième jour ouvré du mois qui suit chaque mois où il y en a eu (douane.gouv.fr). Chacune vient donc dans Argent à partir du jour où elle peut être faite, une déclaration à zéro aussi, avec son jour, sans bruit, et reste jusqu’à ce que vous la disiez déclarée ou l’écartiez : un jour pour déclarer est un jour, jamais une marque rouge.
- Des couples se disputaient pour des chevauchements que personne n’avait cherchés (Thayer et al. 2012), et les plans des familles cassaient aux écarts à la routine (Davidoff, Zimmerman & Dey 2010). Un chevauchement que le changement de quelqu’un d’autre a créé est donc dit ici une fois, jamais comme un compte ni une couleur.

Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 1, 2, 4, 34, 39, 47 et 81.

## Pour aller plus loin {#going-further}

### Temps réel {#real-time}

**Relever les courriels chaque minute**, une ligne à cocher dans la carte **Maintenant**, derrière la porte de la ligne d’état ([Ce qui vous joint](notifications.md#the-button-and-its-card)), relève chaque dossier de chaque adresse toutes les minutes, et garde le Porche ouvert, pour un code ou un mot de passe que vous attendez. La ligne d’état dit jusqu’à quand (« Temps réel jusqu’à 15:55 : chaque dossier est relevé toutes les minutes, et le Porche reste ouvert. »). Il s’arrête de lui-même à la fin des heures où vous l’avez coché, jamais plus tard que le début de la nuit (minuit si aucune nuit n’est réglée), et après une heure s’il est coché la nuit ; décochez-le plus tôt pour revenir au rythme habituel. Les courriels sont aussi relevés chaque minute tant que **Joignable**, dans la même carte, dure.

**Montrer tous les courriels ici, maintenant**, un petit bouton en haut du Porche, à côté de son ⚙, montre toutes les files et toutes les adresses à toute heure, sur cet appareil seulement, jusqu’à **Terminé pour l’instant** ; il n’annonce rien. Pour être joint par tout le monde un moment, sur tous vos appareils, voir [Tout laisser passer](notifications.md#let-everything-through).

### Une adresse publique, protégée {#a-public-address-protected}

Une adresse que vous publiez apporte du travail, et parfois des insultes. Sur sa fiche dans [Comptes](accounts.md#a-mail-address), **Protégée contre le harcèlement** fait lire chacun de ses courriels sur votre appareil avant que vous le voyiez :

- **son ton** : calme, grossier, ou hostile (insultes qui vous visent, harcèlement, menaces), à partir de listes de mots en français et en anglais ;
- **son sujet** : travail, une question, la presse, des remerciements, un don, autre chose.

Les courriels hostiles vont dans leur propre file, repliée, qui ne montre ni le nom de l’expéditeur ni l’objet. En ouvrir un demande d’abord : il peut attendre, aller à quelqu’un de confiance (**Transférer à quelqu’un de confiance**), ou partir (bloqué, supprimé). Le lire quand même est votre choix, au moment qui vous convient. Les autres courriels de l’adresse ont leur propre file, le travail en premier ; là où sa ligne en a la place, chaque courriel dit son sujet, et « grossier » quand il l’est.

**Laisser l’IA le lire d’abord**, en dessous, reste désactivé tant que vous ne l’activez pas. Les courriels de la boîte de réception de cette adresse sont alors envoyés à Claude, d’Anthropic, quel que soit leur expéditeur, y compris ceux qui s’y trouvent déjà quand vous l’activez, pour en dire le ton et le sujet plus finement que des listes de mots. Ce qui quitte votre appareil, c’est l’objet de chaque courriel et les 4 000 premiers caractères de son texte, masqués comme un agent d’IA les reçoit : les codes, les liens de connexion, les numéros de compte et de carte sont cachés, car le bouclier a besoin du ton d’un courriel, pas de ses numéros. La clé du service d’Anthropic se tape une fois dans Comptes et reste dans votre trousseau. Une adresse Microsoft professionnelle ou scolaire n’a pas cet interrupteur : ses courriels sont aussi ceux de son organisation, et les conditions de Microsoft demandent l’accord de l’organisation avant qu’ils aillent chez une autre entreprise ; sa fiche le dit, et ses listes de mots la protègent toujours.

### Les réglages du Porche {#the-porchs-settings}

Le ⚙ en haut du Porche contient ce qui n’appartient qu’au Porche :

- **Projets montrés ici** : quels projets ont une section sur le Porche, un par ligne. Les courriels des autres restent sur leur page dans Projets.
- **Appels ▸ Appels refusés par vos téléphones** : activé sauf si vous l’éteignez, les appels refusés par vos téléphones attendent aussi sur le Porche de cet appareil ; désactivé, chaque téléphone ne liste que les siens, et vos ordinateurs aucun ([Les appels](calls.md#on-your-computers)).
- **Appels ▸ Un appel tombé sur sa messagerie** : 90 secondes, sauf si vous choisissez 60 ou 120 ([Les appels](calls.md#calls-missed)).
- **Comment les courriels sont triés** : chaque file, dans l’ordre du tri, avec ses règles ; sous De personnes que vous connaissez, **Expéditeurs connus**, la liste de ceux que vous avez laissés entrer, sa seule place (l’aide de chaque file, son **?**, dit comment les courriels y arrivent, et ne la modifie plus).

Ce qui appartient à autre chose se règle là où se trouve cette chose : le rang et la protection d’une adresse sur sa fiche dans [Comptes](accounts.md), les règles d’un projet sur sa page dans [Projets](projects.md), qui peut vous écrire et quand dans Paramètres ▸ [Ce qui vous joint](notifications.md#by-person), vos heures dans [Paramètres](settings.md#hours), les mots qui rendent un expéditeur automatique (no-reply…) dans [Paramètres ▸ Mots](settings.md#words), la lecture d’un courriel dans [Paramètres ▸ Affichage](settings.md#display).

#### Certaines adresses d’abord, d’autres en dernier {#some-addresses-first-others-last}

Sur la fiche de chaque adresse dans Comptes, **Priorité** : *Plus important*, *Normal* ou *Moins important*. Les courriels des adresses plus importantes viennent en premier dans chaque file, avec les mots « Plus important » là où leur ligne en a la place, et une file repliée qui en contient s’ouvre d’elle-même. Ceux des moins importantes ne passent pas par le filtre d’accueil et attendent, repliés, en bas. Leurs codes arrivent quand même tout de suite.

## Comparé à d’autres applications {#compared-with-other-apps}

En octobre 2026, d’après la documentation de chaque application ; le second tableau, en novembre.

✓ documenté · en partie, avec une note · ✗ introuvable dans la documentation de l’application (pour Sioul : pas fait) · ? pas confirmé · — sans objet. La colonne de Sioul a été vérifiée dans son code.

HEY porte l’idée la plus proche sur qui peut entrer, avec son Screener et son Imbox ; Gmail, Outlook et Apple Mail rangent les courriels en catégories ou en onglets ; Superhuman découpe la boîte de réception. Proton Mail, Thunderbird et FairEmail sont comparés sur [la page Courriels](mail.md#compared-with-other-apps) : aucun ne retient le premier courriel d’un inconnu ni ne montre les courriels selon des heures.

| | Sioul | HEY | Gmail | Outlook | Apple Mail | Superhuman |
|---|---|---|---|---|---|---|
| Range de lui-même les nouveaux courriels en files | ✓¹ | en partie² | ✓³ | en partie⁴ | ✓⁵ | ✓⁶ |
| Des sections à vous dans la boîte de réception (un projet, un client) | ✓⁷ | ✗⁸ | ✓⁹ | ✗¹⁰ | ✗¹¹ | ✓¹² |
| Le premier courriel d’un inconnu attend que vous le laissiez entrer | ✓ | ✓¹³ | ✗ | en partie¹⁴ | ✗¹⁵ | ✗ |
| Les nouveaux courriels montrés seulement aux heures que vous choisissez | ✓¹⁶ | ✗ | ✗ | en partie¹⁷ | en partie¹⁸ | ✗ |
| Des notifications selon qui écrit, et quand il peut vous joindre | ✓¹⁹ | en partie²⁰ | en partie²¹ | en partie²² | en partie²³ | en partie²⁴ |
| Le code que vous venez de demander à un site, tout de suite | ✓²⁵ | ✗ | ?²⁶ | ✗ | ✓²⁷ | ✗ |
| Ni compteurs de non-lus ni pastilles | ✓²⁸ | ✓²⁹ | ?³⁰ | ✗³¹ | ✗³² | ✗³³ |
| Courriels falsifiés et noms empruntés mis de côté d’abord, avec la raison | ✓ | en partie³⁴ | en partie³⁵ | en partie³⁶ | en partie³⁷ | —³⁸ |
| Ne supprime rien de lui-même | ✓³⁹ | ✗⁴⁰ | ✗⁴¹ | ✗⁴¹ | ✗⁴¹ | —³⁸ |
| Les courriels hostiles envoyés à une adresse publique retenus, leurs mots cachés | ✓ | ✗⁴² | ✗⁴² | ✗⁴² | ✗⁴² | ✗⁴² |
| Fonctionne avec les adresses que vous avez déjà | en partie⁴³ | ✗⁴⁴ | en partie⁴⁵ | ✓ | ✓ | en partie⁴⁶ |

1. Sioul : les personnes que vous connaissez, quelqu’un de nouveau, un projet, les infolettres et les notifications, ce qui est mis de côté.
2. HEY : vous choisissez, pour chaque expéditeur que vous laissez entrer, l’Imbox, The Feed ou la Paper Trail ; « HEY ne déplace rien tant que vous ne le lui dites pas ».
3. Gmail : cinq catégories fixes (Principale, Réseaux sociaux, Promotions, Notifications, Forums).
4. Outlook : deux onglets, Prioritaire et Autres.
5. Apple Mail : quatre catégories fixes (Principal, Transactions, Mises à jour, Promotions), depuis iOS 18.2 et macOS 15.4, pas dans tous les pays.
6. Superhuman : Important et Other, et des découpages tout faits (VIP, Team, News, Calendar).
7. Sioul : une file par projet, selon ses expéditeurs, ses domaines ou des mots.
8. HEY : trois endroits fixes ; à la place, des étiquettes, des regroupements et des enchaînements.
9. Gmail : « Plusieurs boîtes de réception », sur un ordinateur, faites de recherches ou de libellés.
10. Outlook : deux onglets ; à la place, des dossiers et des règles.
11. Apple Mail : des catégories fixes ; sur un Mac, les boîtes aux lettres intelligentes sont des recherches enregistrées à côté de la boîte de réception.
12. Superhuman : des découpages à vous, par expéditeur, destinataire, objet ou libellé.
13. HEY : le Screener ; votre décision reste privée et peut couvrir tout un domaine.
14. Outlook : Sender Screening, pour les comptes Microsoft personnels, désactivé tant que vous ne l’activez pas ; les courriels des nouveaux expéditeurs attendent en haut de la boîte de réception que vous les autorisiez ou les bloquiez.
15. Apple Mail n’en a pas ; c’est l’app Messages qui filtre les expéditeurs inconnus.
16. Sioul : hors de vos heures, le Porche ne montre que les codes que vous avez demandés, ce que vous vous envoyez, et les courriels des cercles que vous laissez passer à ce moment-là (vos expéditeurs sûrs et les personnes qui passent toujours, sauf si vous le changez).
17. Outlook : sur un téléphone, les notifications peuvent se taire selon un horaire ; les courriels eux-mêmes restent affichés.
18. Apple : un mode de concentration, qui est un réglage du système, peut ne montrer que certains comptes à des heures choisies.
19. Sioul : une seule notification discrète par lot, aux heures que le cercle de chaque expéditeur permet.
20. HEY : notifications désactivées par défaut, activées pour les personnes ou les fils que vous choisissez ; pas d’horaire dans sa documentation.
21. Gmail : tous les courriels, la priorité haute seulement, ou rien ; par libellé sur Android.
22. Outlook : sur un téléphone, tous les courriels, Prioritaire seulement, ou rien, et des heures de calme.
23. Apple Mail : les VIP et les boîtes choisies ; les heures par le mode de concentration du système.
24. Superhuman : la priorité haute seulement, ou les découpages choisis sur un téléphone ; pas d’horaire dans sa documentation.
25. Sioul : une notification avec le code, sur un ordinateur (avec **Copier le code** sous Linux) et sur Android (avec **Copier le code** et **Ouvrir le courriel**) ; sa ligne en haut du Porche, et sur Android la carte de l’écran d’accueil.
26. Gmail : pas dans la documentation de Google ; seule la presse rapporte une carte « Copier le code » dans ses applications.
27. Apple : les codes reçus dans Mail se remplissent d’eux-mêmes dans Safari, depuis iOS 17 et macOS Sonoma.
28. Sioul n’en montre aucun ; sur Android, ses notifications sont faites sans le point du lanceur sur l’icône de Sioul.
29. HEY : pas de compteurs, et pas de pastilles, par principe.
30. Gmail : pas confirmé dans la documentation de Google.
31. Outlook : la pastille de l’application compte les courriels non lus, tout ou Prioritaire seulement ; iOS peut la désactiver.
32. Apple Mail : des pastilles par compte, qu’on peut désactiver ; sur un iPhone, le nombre est celui de la catégorie Principal.
33. Superhuman : chaque découpage montre son nombre de conversations ; la pastille sur ordinateur compte le découpage en cours.
34. HEY : un avertissement sur les courriels d’un expéditeur que vous avez laissé entrer quand ils échouent aux vérifications de son domaine.
35. Gmail : un point d’interrogation sur les courriels non authentifiés ; un indésirable dit pourquoi, une adresse qui imite celle d’un expéditeur connu parmi les raisons.
36. Outlook : un « ? » et « via » ; la détection d’usurpation seulement dans Defender pour Office 365, pour les entreprises.
37. Apple : iCloud Mail applique la politique DMARC du domaine de l’expéditeur sur ses serveurs ; les guides d’Apple ne montrent aucune raison donnée dans Mail.
38. Superhuman lit des boîtes Gmail ou Microsoft 365 : leurs vérifications et leurs suppressions s’appliquent.
39. Sioul ne supprime rien ; votre fournisseur peut vider son propre dossier Indésirables (Gmail au bout de 30 jours).
40. HEY : les indésirables et les courriels refusés à l’accueil supprimés au bout de 90 jours.
41. Les indésirables supprimés au bout de 30 jours (Outlook.com : entre 10 et 30 jours ; Apple : dans iCloud Mail).
42. Ils permettent de bloquer ou de refuser un expéditeur une fois qu’on l’a lu ; aucun ne retient les courriels selon leur ton.
43. Sioul : tout serveur IMAP et SMTP ; Gmail avec une clé Google à vous ou un mot de passe d’application ; Outlook.com, Hotmail et Microsoft 365 connectés sur la page de Microsoft, pas encore essayés avec un vrai compte Microsoft.
44. HEY : les adresses HEY seulement ; les autres courriels peuvent y être transférés.
45. Gmail : les autres comptes dans ses applications pour téléphone ; sur le web, jusqu’en janvier 2027.
46. Superhuman : les comptes Gmail et Microsoft 365 seulement.

**Regrouper les courriels, et quand ils viennent**

Sur le moment où les courriels viennent, SaneBox et Shortwave s’approchent plus que tout outil du premier tableau, et vont plus loin que Sioul sur certains points. Le Digest de SaneBox résume ce qui a attendu aux jours et aux heures que vous choisissez, là où l’unique notification de Sioul dit combien de courriels attendent et nomme les premiers expéditeurs. Les horaires de distribution de Shortwave retiennent les courriels de n’importe quel libellé, expéditeur ou liste jusqu’aux heures que vous lui donnez. Aucune page lue ne décrit toute la vue de vos courriels suivant à la fois vos heures et le cercle de chaque expéditeur, ce que fait le Porche.

| | Sioul | HEY | Gmail | Superhuman | SaneBox | Spark | Shortwave |
|---|---|---|---|---|---|---|---|
| Les courriels moins urgents regroupés à part | ✓¹ | ✓² | ✓³ | ✓⁴ | ✓⁵ | ✓⁶ | ✓⁷ |
| Les courriels retenus jusqu’aux heures que vous choisissez | ✓⁸ | ✗ | ✗ | ✗ | en partie⁹ | ✗ | ✓¹⁰ |
| Ce qui a attendu résumé aux heures que vous choisissez | en partie¹¹ | ✗ | en partie¹² | ?¹³ | ✓¹⁴ | ✗ | ?¹⁵ |
| Des notifications selon qui écrit, et quand il peut vous joindre | ✓¹⁶ | en partie¹⁷ | en partie¹⁸ | en partie¹⁹ | ?²⁰ | en partie²¹ | en partie²² |

1. Sioul : des files sur le Porche ; infolettres et notifications repliées ([Les files](#the-lanes)).
2. HEY : pour chaque expéditeur, l’Imbox, The Feed ou la Paper Trail. The Feed tient les infolettres, la Paper Trail les reçus et les confirmations.
3. Gmail : cinq catégories fixes.
4. Superhuman : un découpage à vous pour les infolettres.
5. SaneBox : déplace les courriels moins importants dans un dossier, @SaneLater, sur votre propre serveur de courriel.
6. Spark : trie en courriels personnels, infolettres et notifications, les personnes en haut.
7. Shortwave : des regroupements, une ligne dans la boîte par libellé, expéditeur ou liste de diffusion.
8. Sioul : en dehors de vos heures, le Porche ne montre que les courriels des cercles que vous laissez passer à ce moment-là, et rien du reste jusqu’à vos heures ([Quand il ouvre](#when-it-opens)) ; la page Courriels le liste toujours, selon ce à quoi sert chaque adresse.
9. SaneBox : les courriels moins importants vont dans un dossier que vous pouvez ouvrir à tout moment ; seul le Digest vient à heures fixes.
10. Shortwave : des horaires de distribution pour n’importe quel libellé, expéditeur, liste de diffusion ou canal, aux heures que vous choisissez. Les courriels retenus restent sur leur page Snoozed et dans la recherche.
11. Sioul : une notification quand le moment vient (« Le Porche ouvre : trois courriels vous attendent. »), avec les premiers expéditeurs et sujets, puis le Porche lui-même ([Les nouveaux courriels, dits à leurs heures](#new-mail-told-at-its-times)).
12. Gmail : AI Inbox donne des tâches suggérées et des sujets à rattraper, en bêta, aux États-Unis et en anglais, sur les offres payantes, depuis l’onglet Principale. Vous l’ouvrez et l’actualisez ; aucun horaire dans sa documentation.
13. Superhuman : rien de tel dans les pages lues ; son centre d’aide a refusé la lecture ce jour-là.
14. SaneBox : le Digest, un résumé de ses dossiers, aux jours et aux heures que vous choisissez.
15. Shortwave : sa page de tarifs nomme des résumés de la boîte par IA ; qu’ils viennent selon un horaire n’est pas confirmé.
16. Sioul : une seule notification discrète par lot, aux heures que le cercle de chaque expéditeur permet.
17. HEY : notifications désactivées par défaut, activées pour les personnes ou les fils que vous choisissez ; pas d’horaire dans sa documentation.
18. Gmail : tous les courriels, seulement les prioritaires, ou aucun ; par libellé sur Android. Avec les catégories, les notifications de nouveaux courriels ne couvrent que Principale.
19. Superhuman : la priorité haute seulement, ou les découpages choisis sur un téléphone ; pas d’horaire dans sa documentation.
20. SaneBox « doesn’t send or receive emails » ; les pages lues ne parlent pas des notifications sur téléphone.
21. Spark : seuls les expéditeurs prioritaires notifient ; les inconnus et les courriels automatiques sont muets. Aucun horaire sur cette page.
22. Shortwave : des notifications réglées par libellé ou expéditeur ; que les horaires de distribution les retiennent aussi n’est pas dit.

??? info "Sources (en anglais)"
    Le centre d’aide de Superhuman a été lu par sa propre interface publique, ses pages refusant ce jour-là la lecture automatique.

    - HEY, fonctions (le Screener, l’Imbox, The Feed, Paper Trail, notifications, enchaînements) : <https://www.hey.com/features/>, lu le 8 octobre 2026.
    - HEY, la façon HEY (pas de nombres) : <https://www.hey.com/the-hey-way/>, lu le 8 octobre 2026.
    - HEY, notifications (pas de pastilles) : <https://help.hey.com/article/772-notifications>, lu le 8 octobre 2026.
    - HEY, expéditeurs usurpés : <https://help.hey.com/article/741-how-did-a-spammer-spoof-my-email-address>, lu le 8 octobre 2026.
    - HEY, vider la corbeille, les indésirables et les courriels refusés (90 jours) : <https://help.hey.com/article/1014-empty-trash-spam-or-screened-out>, lu le 8 octobre 2026.
    - HEY, étiquettes : <https://help.hey.com/article/884-labels>, lu le 8 octobre 2026.
    - HEY, questions fréquentes (pas d’IMAP, courriels transférés) : <https://www.hey.com/faqs/>, lu le 8 octobre 2026.
    - HEY, applications : <https://www.hey.com/apps/>, lu le 8 octobre 2026.
    - Gmail, catégories : <https://support.google.com/mail/answer/3094499>, lu le 8 octobre 2026.
    - Gmail, types de boîte de réception et « Plusieurs boîtes de réception » : <https://support.google.com/mail/answer/186531>, lu le 8 octobre 2026.
    - Gmail, notifications : <https://support.google.com/mail/answer/1075549>, lu le 8 octobre 2026.
    - Gmail, authentification : <https://support.google.com/mail/answer/180707>, lu le 8 octobre 2026.
    - Gmail, indésirables et raisons affichées : <https://support.google.com/mail/answer/1366858>, lu le 8 octobre 2026.
    - Gmail, indésirables et corbeille supprimés au bout de 30 jours : <https://support.google.com/mail/answer/7015314>, lu le 8 octobre 2026.
    - Gmail, autres comptes : <https://support.google.com/mail/answer/16604719> et <https://support.google.com/mail/answer/17101213>, lu le 8 octobre 2026.
    - Outlook, boîte de réception Prioritaire : <https://support.microsoft.com/en-us/outlook/mail/focused-inbox-for-outlook>, lu le 8 octobre 2026.
    - Outlook, Sender Screening : <https://support.microsoft.com/en-us/outlook/sender-screening>, lu le 8 octobre 2026.
    - Outlook, notifications et heures de calme : <https://support.microsoft.com/en-us/outlook/how-can-i-turn-push-notifications-and-sounds-on-or-off>, lu le 8 octobre 2026.
    - Outlook, la pastille : <https://support.microsoft.com/en-us/outlook/what-does-the-badge-count-icon-represent-and-how-do-i-change-it>, lu le 8 octobre 2026.
    - Outlook, hameçonnage et comportements suspects : <https://support.microsoft.com/en-us/outlook/mail/phishing-and-suspicious-behavior-in-outlook>, lu le 8 octobre 2026.
    - Outlook, politiques anti-hameçonnage de Defender pour Office 365 : <https://learn.microsoft.com/en-us/defender-office-365/anti-phishing-policies-about>, lu le 8 octobre 2026.
    - Outlook, filtre des courriels indésirables (30 jours) : <https://support.microsoft.com/en-us/outlook/filter-junk-email-and-spam-in-outlook>, lu le 8 octobre 2026.
    - Outlook, courriels mis aux indésirables par erreur (10 à 30 jours) : <https://support.microsoft.com/en-us/office/mail-goes-to-the-junk-folder-by-mistake-f409b58c-2617-47e2-8a97-cab612d98eff>, lu le 8 octobre 2026.
    - Apple Mail, catégories : <https://support.apple.com/guide/iphone/use-categories-iphfe4a36baf/ios>, lu le 8 octobre 2026.
    - Apple, versions qui ont les catégories : <https://support.apple.com/en-us/121161> et <https://support.apple.com/en-us/120283>, lu le 8 octobre 2026.
    - Apple Mail, règles et boîtes aux lettres intelligentes sur un Mac : <https://support.apple.com/guide/mail/automatically-sort-incoming-emails-mlhlp1190/mac>, lu le 8 octobre 2026.
    - Apple Mail, filtres de concentration : <https://support.apple.com/guide/iphone/filter-emails-iph057d5e515/ios>, lu le 8 octobre 2026.
    - Apple Mail, notifications et VIP : <https://support.apple.com/guide/iphone/set-email-notifications-iphc13a970c8/ios>, lu le 8 octobre 2026.
    - Apple Mail, consulter ses courriels (la pastille) : <https://support.apple.com/guide/iphone/check-your-email-iph461684497/ios>, lu le 8 octobre 2026.
    - Apple, les codes reçus dans Mail : <https://support.apple.com/en-us/118723>, lu le 8 octobre 2026.
    - Apple, annonce de macOS Sonoma (les codes de Mail dans Safari) : <https://www.apple.com/newsroom/2023/06/macos-sonoma-brings-new-capabilities-for-elevating-productivity-and-creativity/>, lu le 8 octobre 2026.
    - Apple, filtrer les expéditeurs inconnus dans Messages : <https://support.apple.com/guide/iphone/screen-and-filter-texts-iph203ab0be4/ios>, lu le 8 octobre 2026.
    - Apple, vérifications d’iCloud Mail : <https://support.apple.com/en-us/102322>, lu le 8 octobre 2026.
    - Apple, courriels indésirables dans iCloud (30 jours) : <https://support.apple.com/guide/icloud/manage-junk-mail-mm6b1a2ced/icloud>, lu le 8 octobre 2026.
    - Superhuman, Split Inbox par défaut : <https://help.superhuman.com/hc/en-us/articles/46005619081101-Default-Split-Inbox>, lu le 8 octobre 2026.
    - Superhuman, Split Inbox personnalisé : <https://help.superhuman.com/hc/en-us/articles/46005636204941-Custom-Split-Inbox>, lu le 8 octobre 2026.
    - Superhuman, notifications (et pastilles) : <https://help.superhuman.com/hc/en-us/articles/46005802618765-Email-Notifications>, lu le 8 octobre 2026.
    - Superhuman, gérer les comptes : <https://help.superhuman.com/hc/en-us/articles/46005777934733-Managing-Accounts>, lu le 8 octobre 2026.
    - Superhuman, éviter les indésirables (le filtrage est celui du fournisseur) : <https://help.superhuman.com/hc/en-us/articles/46005520093453-Keeping-Your-Emails-Out-of-Spam>, lu le 8 octobre 2026.
    - Superhuman, téléchargement (plateformes) : <https://help.superhuman.com/hc/en-us/articles/46005778798605-Download-Superhuman-Mail>, lu le 8 octobre 2026.
    - HEY, The Feed : <https://www.hey.com/features/the-feed/>, lu le 6 novembre 2026.
    - HEY, la Paper Trail : <https://www.hey.com/features/paper-trail/>, lu le 6 novembre 2026.
    - Gmail, les catégories : <https://support.google.com/mail/answer/3094499?hl=en>, lu le 6 novembre 2026.
    - Gmail, AI Inbox : <https://support.google.com/mail/answer/16845247>, lu le 6 novembre 2026.
    - Superhuman, découper sa boîte (2021) : <https://blog.superhuman.com/how-to-split-your-inbox-in-superhuman/>, lu le 6 novembre 2026.
    - Superhuman, arrêter le courriel inutile (2025) : <https://blog.superhuman.com/how-to-stop-unnecessary-email/>, lu le 6 novembre 2026.
    - SaneBox, comment il fonctionne : <https://www.sanebox.com/help/155-how-does-sanebox-work>, lu le 6 novembre 2026.
    - SaneBox, le Digest : <https://www.sanebox.com/help/170-daily-digest-how-to-guide>, lu le 6 novembre 2026.
    - SaneBox, quand vient le Digest : <https://www.sanebox.com/help/176-daily-digest-do-you-fear-missing-important-emails>, lu le 6 novembre 2026.
    - Spark, sa boîte intelligente : <https://sparkmailapp.com/features/smart_inbox>, lu le 6 novembre 2026.
    - Spark, ses notifications intelligentes : <https://sparkmailapp.com/features/smart_notifications>, lu le 6 novembre 2026.
    - Shortwave, ses réglages et horaires de distribution : <https://www.shortwave.com/docs/guides/customize-your-shortwave-settings/>, lu le 6 novembre 2026.
    - Shortwave, la distribution groupée (2022, mise à jour en 2023) : <https://www.shortwave.com/blog/batched-delivery/>, lu le 6 novembre 2026.
    - Shortwave, les regroupements : <https://www.shortwave.com/docs/guides/bundles/>, lu le 6 novembre 2026.
    - Shortwave, les tarifs : <https://www.shortwave.com/pricing/>, lu le 6 novembre 2026.

## Côté technique {#for-technical-readers}

### L’ordre des files {#the-order-of-the-lanes}

Les files sont décidées dans cet ordre, ce qui vous protège le plus d’abord : mis de côté (falsifié, un nom emprunté, l’indésirable selon votre fournisseur sur les courriels d’un inconnu) ; hostile, pour une adresse protégée ; ce que votre propre filtre a retenu ; les codes et les liens ; un projet ; les courriels de vous-même, quand ils sont vérifiés ; la file propre d’une adresse protégée ; les adresses moins importantes ; les infolettres et les expéditeurs automatiques (`List-Id`, `List-Unsubscribe`, `Precedence: bulk`, les adresses comme no-reply) ; l’attente de votre accord ; les personnes que vous connaissez. Un courriel d’une conversation qu’un projet tient va aussi dans ce projet, de la part de quelqu’un de cette conversation seulement, sauf s’il a été mis de côté, si c’est un code ou s’il est hostile. Les expéditeurs bloqués sont écartés avant tout cela.

### Avant qu’aucune liste soit lue {#before-any-list-is-read}

Chaque courriel est d’abord vérifié ([comment un expéditeur est vérifié](mail.md#how-a-sender-is-checked)). Les courriels falsifiés sont mis de côté quoi que disent vos listes, même quand ils nomment quelqu’un que vous avez marqué sûr. Un nom emprunté n’est cherché que dans les courriels de quelqu’un que Sioul ne connaît pas : une personne de vos carnets d’adresses, laissée entrer, sûre, ou sur une liste par sa propre adresse garde le nom qu’elle utilise, et n’est jamais prise pour une usurpation. Un courriel que rien n’authentifie (SPF et DKIM ont tous deux échoué, sans DMARC qui passe ni sceau ARC de votre fournisseur ou de l’un de vos domaines) est lu comme celui d’un inconnu : pas de file des personnes connues, les heures d’un inconnu, aucune protection contre les avis sur les indésirables, aucune file de projet par son adresse, et un nom emprunté y est trouvé quelle que soit l’adresse qu’il montre. Les avis sur les indésirables ne s’appliquent qu’aux inconnus, ceux de votre fournisseur (les en-têtes de SpamAssassin ou de rspamd, lus seulement là où votre fournisseur les a écrits) comme ceux de votre propre filtre : jamais à vos carnets d’adresses, à vos listes, à ceux que vous avez laissés entrer, à un code, aux courriels d’un projet, à vos propres courriels vérifiés, ni à un courriel dont vous avez dit qu’il n’était pas indésirable, sur n’importe quel appareil ou dans un autre logiciel de courriel (`$NotJunk`).

### Les codes {#codes}

Chaque boîte de réception reste ouverte avec IMAP IDLE (RFC 2177), renouvelé toutes les cinq minutes : un code vous parvient quelques secondes après avoir atteint votre fournisseur. Le détecteur lit le français et l’anglais : les codes de 4 à 8 chiffres, groupés ou préfixés (`123-456`, `G-482913`), lettres et chiffres à côté de leurs mots ; les mots de passe temporaires, les réinitialisations, les liens de connexion et les adresses à confirmer. Les dates, les prix, les numéros de téléphone, les codes postaux et les codes des magasins sont écartés. Avec les en-têtes d’une infolettre, seuls l’objet et les 1 000 premiers caractères sont lus, là où un site met ce que vous avez demandé. Un code dure ce que dit son courriel, une semaine au plus ; sinon 30 minutes, un lien de connexion une heure, une réinitialisation deux heures, une adresse à confirmer un jour, un mot de passe temporaire une semaine. Un code qui échoue à DMARC sous la politique de son domaine est falsifié, en-têtes de liste ou non.

### Ce que le Porche garde, et où {#what-the-porch-keeps-and-where}

La relève utilise `EXAMINE` et `BODY.PEEK` : rien n’est marqué comme lu. **Terminé pour l’instant** est gardé sur votre appareil, comme le courriel le plus récent montré pour chaque adresse (son UIDVALIDITY et son UID), et rejoint vos autres appareils scellé quand vous partagez entre eux ; le serveur n’en sait jamais rien.

Chaque ligne est un *avis*, nommé par sa source seule, la même sur chaque appareil (un courriel par son adresse et son Message-ID). Ce que vous en dites (**Écarter**, **Marquer comme lu**) est une ligne dans le journal propre de votre appareil, qui rejoint vos autres appareils scellée ; le mot le plus récent l’emporte. Un mot est oublié une semaine après avoir été dit, une fois que ce dont il parle a quitté le Porche. Un Sioul trop ancien pour connaître ce journal lit encore les mots sur les appels et les messages du téléphone, écrits là où il les cherche.

### Les notifications {#notifications}

Chaque appareil tient un registre de ce qu’il a dit, en empreintes (aucune adresse, aucun Message-ID), pendant 30 jours, pour que rien ne soit dit deux fois. Avec un téléphone et un ordinateur, seul l’appareil dont vous vous êtes servi en dernier le dit ; une fois que vous avez dit [à quoi sert chaque appareil](hours.md#what-each-device-is-for), ce qui n’est pas pour lui attend un appareil fait pour cela. Sur un téléphone, seul un lot qui contient quelqu’un qui passe toujours traverse le « Ne pas déranger » que Sioul a mis, avec un son ; sur un ordinateur, aucune notification de nouveaux courriels ne le traverse : le Porche garde les courriels.

### La lecture par l’IA d’une adresse protégée {#the-ai-reading-of-a-protected-address}

Désactivée tant que vous ne l’activez pas pour une adresse. Chaque courriel de la boîte de réception de cette adresse que l’IA n’a pas encore lu, quel que soit son expéditeur, est alors envoyé à l’API d’Anthropic (Claude Haiku 4.5), les plus récents d’abord, vingt à la fois : son objet et les 4 000 premiers caractères de son texte, avec les masques que reçoit un agent d’IA (les codes, les liens de connexion, les IBAN, les numéros de carte et de sécurité sociale cachés ; un courriel qui donne un mot de passe retenu en entier). Claude répond par un ton, un sujet et une ligne neutre ; la réponse est gardée sur votre appareil sous le Message-ID du courriel et une empreinte de qui l’a envoyé et de ce qu’il dit, pour que le courriel ne soit pas envoyé de nouveau, et qu’un courriel qui emprunte le Message-ID d’un autre soit lu à nouveau. Une réponse qui n’a pas la forme demandée n’est pas gardée : les listes de mots jugent ce courriel, et il est envoyé une fois de plus au plus, au tour suivant ; après une seconde réponse de ce type, plus jamais, pour que son objet et son texte ne partent pas chez Anthropic à chaque tour. La clé du service d’Anthropic reste dans votre trousseau, et aucune redirection n’est suivie, pour que la clé n’aille qu’à Anthropic.
