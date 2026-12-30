
# Pourquoi Sioul fonctionne ainsi {#why}

La page d’accueil dit la thèse et les quatre règles ; cette page dit ce qui en découle, et pour qui.

## Pas un écosystème {#not-an-ecosystem}

**Ce n’est pas un écosystème : c’est une interface qui relie des standards ouverts.** Vos courriels restent sur leur serveur IMAP, vos agendas et vos tâches en CalDAV, vos contacts en CardDAV, vos fichiers en WebDAV ou sur n’importe quel disque en ligne, vos notes en Markdown, vos courriels scellés en OpenPGP, vos mots de passe dans Bitwarden, vos clés de sécurité en WebAuthn et FIDO2. Sioul les relie par les liens qu’il garde entre les choses qu’ils tiennent (un courriel, sa tâche, son rendez-vous, la personne qui a écrit ; depuis n’importe laquelle, **Les voir tous** ouvre le graphe de ses [liens](ties.md)), et les personnes autour de vous n’y sont jamais enfermées : elles gardent leurs propres outils standard. Un parent fait venir l’emploi du temps de l’école depuis Skolengo dans un agenda CalDAV partagé avec l’autre parent, qui le lit et y ajoute avec DAVx⁵, Thunderbird ou Nextcloud, sans Sioul. Les rendez-vous de Planity deviennent un agenda et un carnet d’adresses, les tickets de GitHub une liste de tâches, de la même façon. Les filtres de courriel de Sioul trient vos courriels sur le serveur IMAP lui-même : n’importe quel autre logiciel de courriel les trouve triés. Les règles sont de l’automatisation par-dessus ces liens : quand quelque chose arrive, elles agissent par-delà les frontières entre standards, un appel manqué faisant une tâche dans une liste CalDAV, un courriel lu en IMAP allant à son projet ([Les règles](rules.md)). Ce qui ouvre chaque type de données sans Sioul : [Votre administratif reste utilisable sans Sioul](without-sioul.md).

## Pour qui {#who-it-is-for}

**Il est fait pour les personnes qui en ont le plus besoin, à partir de la recherche plutôt que du goût.** Sioul est conçu pour les personnes à qui l’administratif coûte le plus, celles dont l’énergie ou la pensée est limitée ou change d’un jour à l’autre : les personnes neuroatypiques, dont les personnes autistes et celles qui ont un TDAH ; les personnes touchées par un trouble de stress post-traumatique (TSPT) ou par les effets d’un traumatisme ; celles qui vivent avec de l’anxiété, une dépression ou un épuisement ; avec une encéphalomyélite myalgique (EM/SFC, le syndrome de fatigue chronique), un covid long ou une autre maladie qui limite l’énergie ou la pensée ; avec un trouble des conduites alimentaires ; et toutes les personnes qui connaissent l’anxiété administrative, l’appréhension qu’une lettre, un formulaire ou un appel d’une administration peut provoquer : le TDAH rend les démarches plus difficiles à commencer et à suivre, le TSPT peut faire d’une demande d’administration le rappel d’un mal subi, et les deux vont souvent ensemble. Sa conception est sensible au trauma : la sécurité, la prévisibilité et le choix passent d’abord, rien ne vous surprend ni ne vous blâme, et ce que vous faites peut être annulé partout où le service concerné le permet. Ses choix de conception sont fondés sur des études publiées : pour chacun, les notes disent ce que les études ont trouvé, la force de leurs preuves, et ce que ces preuves ont conduit Sioul à construire ou à refuser ([ce que dit la recherche, en anglais](https://sioul.aurelienpierre.com/dev/research.html)).

## Vous décidez de ce qui passe {#you-decide-what-gets-through}

Le monde n’accède pas directement à votre attention. Les courriels, les appels, les messages des autres applications, les sites que vous gardez, les rappels et les médicaments passent tous par les mêmes règles, et c’est vous qui les fixez. Chaque moment de votre journée a les siennes : le travail, vos démarches, les loisirs, les repas, le sommeil, et le temps libre ou la pause que vous prenez d’un appui sur un bouton.

Certaines choses arrivent tout de suite : le code que vous venez de demander à un site, un médicament, l’appel de quelqu’un que vous avez choisi. D’autres attendent leur moment : les courriels d’un client attendent vos heures de travail, ceux des impôts vos heures de démarches, et le travail de personne n’atteint votre soirée. La page Courriels réunit toutes vos adresses en une seule liste, chacune montrée aux heures auxquelles elle sert. D’autres s’affichent là où vous regardez, sous le Porche ou sur l’écran d’accueil de votre téléphone, sans notification. D’autres ne vous joignent jamais, comme les expéditeurs que vous avez bloqués.

**Être affiché n’est pas être dérangé.** Ce qui attend sous le Porche ne vous demande rien tant que vous ne regardez pas ; seul ce que vous avez permis peut vous interrompre.

La plupart des logiciels laissent chaque application décider quand elle peut vous interrompre. Sioul fait l’inverse : vous fixez les règles une fois, et elles valent pour vos courriels, vos appels, vos messages, vos sites et vos rappels. [Ce qui vous joint, et quand](notifications.md)

<figure markdown="span">
  [![La fenêtre de Sioul. À gauche, les lieux, une icône chacun. À droite, le Porche, ouvert jusqu’à 17:00 : un lien de confirmation et un code à usage unique avec son bouton Copier, puis les courriels d’un projet, de vous-même et de personnes que vous connaissez.](../assets/screens/fr/porch.png){ loading=lazy }](../assets/screens/fr/porch.png "Ouvrir l’image en grand")
  <figcaption>Le Porche : ce qui est arrivé attend les heures que vous avez choisies ; les codes que vous venez de demander arrivent tout de suite.</figcaption>
</figure>

### Vos appareils suivent vos limites {#your-devices-follow-your-boundaries}

Votre attention n’appartient pas à chaque appareil séparément. Votre ordinateur et votre téléphone sont deux accès aux mêmes règles : ce que vous réglez sur l’un voyage vers les autres, scellé, par un dossier que votre propre application de synchronisation transporte. Quand vos heures de travail finissent, le travail attend sur tous.

« Ne pas déranger » est un seul interrupteur pour tous vos appareils : mis sur votre ordinateur, il vaut sur votre téléphone, en général en quelques minutes, et inversement. Une pause et le temps libre voyagent de la même façon. Chaque appareil met alors son propre système en silence, autant que ce système le permet à une application.

Les appels suivent les mêmes règles. Sur un téléphone Android, Sioul les filtre : l’appel de quelqu’un qui ne peut pas vous joindre maintenant est refusé simplement et part sur votre messagerie, et le Porche vous dit ensuite qui a appelé. Un appel manqué de quelqu’un que vous connaissez peut devenir une tâche, « Rappeler », qui se fait d’elle-même une fois que vous vous êtes parlé. Sioul ne répond jamais à un appel et n’écoute jamais. Quand vous attendez l’appel d’un numéro que vous ne connaissez peut-être pas, un clic sur n’importe lequel de vos appareils, votre ordinateur compris, laisse sonner ces numéros pendant une heure. [« Ne pas déranger » sur tous vos appareils](notifications.md#do-not-disturb-on-every-device) · [Les appels](calls.md)

### Un filtre qui apprend ce qui peut attendre {#a-filter-that-learns-what-can-wait}

La plupart des filtres à indésirables gardent une boîte de réception en ordre. Celui de Sioul protège votre attention : il décide de ce qui peut attendre. Il apprend de vos propres courriels, sur chacun de vos appareils, votre téléphone aussi : de vos dossiers d’indésirables, et de chaque courriel que vous marquez comme indésirable ou non, sur n’importe lequel d’entre eux. Sioul n’envoie vos courriels à aucun service de filtrage.

Il ne juge que les courriels des inconnus, jamais ceux de quelqu’un que vous connaissez, un code que vous avez demandé ou les courriels d’un projet. Il ne prétend pas non plus être sûr : ce qui ressemble à un indésirable, ou pourrait en être un, attend dans une file repliée sous le Porche, sans compte ni notification, que vous ayez le temps d’y regarder. Vous choisissez ce qu’il fait de chaque avis ; tant que vous n’avez pas choisi, il ne déplace rien. [Les indésirables, et votre propre filtre](porch.md#spam-and-your-own-filter)

### Vos messages de retour dans vos courriels, scellés {#your-letters-back-in-your-mail}

Le courriel ordinaire n’est pas chiffré de bout en bout de façon fiable : les serveurs ne le chiffrent entre eux que si les deux l’acceptent, et il attend, lisible, dans chaque boîte qu’il traverse. Alors les banques, les assurances et les administrations ont chacune bâti une « messagerie sécurisée », derrière son identifiant et son code. Votre propre boîte reçoit tout au plus un avis : quelque chose vous attend. Chaque organisme devient un endroit de plus à retenir, un mot de passe de plus, un code de plus : un travail qui pèse le plus quand la mémoire, l’organisation ou l’énergie manquent, comme cela peut arriver avec un TDAH, une dépression, un épuisement professionnel ou un TSPT. Et les réserves de données derrière ces portails n’étaient pas sûres non plus : depuis 2020, des violations de données chez France Travail, chez deux opérateurs de tiers payant des complémentaires santé et chez France Titres ont exposé les données de dizaines de millions de personnes.

Sioul ne chiffre pas les courriels pour le principe. OpenPGP, une clé qui reste sur votre clé de sécurité (sur un ordinateur, et sur un téléphone ou une tablette, tenue contre lui ou branchée), un gestionnaire de mots de passe et la deuxième étape de connexion sont là pour que les messages puissent revenir au courriel, scellés pour vous seul : aucun organisme n’a plus besoin d’une réserve unique des messages de tout le monde, et de votre côté tout tient dans une fenêtre. Cela dépend de l’organisme : Sioul peut recevoir et envoyer des courriels chiffrés, mais ne peut pas obliger un organisme à en écrire. En attendant qu’ils le fassent, Sioul réunit aussi leurs portails en un seul endroit. [Pourquoi, avec les sources](privacy-security.md#why-sioul-encrypts-mail)

## Au quotidien {#day-to-day}

### Vos besoins d’abord, ensuite le travail {#your-needs-first-then-the-work}

Vous réglez d’abord vos repas, votre repos et votre sommeil. Ils sont gardés libres dans le plan, comme le temps de vous préparer, d’y aller et de revenir autour de chaque événement. Chaque jour, vous pouvez dire comment il est : clair, brume ou brouillard ; un jour de brume ou de brouillard tient moins. En fin de journée, vous pouvez dire si c’était trop plein, juste ce qu’il faut ou trop vide, et le plan en apprend ce que tient une journée pour vous ; il ne devine jamais votre état d’après ce que vous faites. Le travail va dans les heures que vous lui avez données, sous la forme d’une seule étape suivante, avec la raison pour laquelle elle vient maintenant. Rien n’est jamais en retard : une date dans le plan n’est pas une dette.

### Ouvert toute la journée {#leave-it-open-all-day}

Sioul est fait pour rester ouvert jour et nuit, sur l’ordinateur comme en arrière-plan sur un téléphone ou une tablette, et pour s’y faire oublier, sur batterie aussi. Il ne travaille que quand quelque chose a changé. Le Porche n’est pas refait quand aucun courriel n’est venu, et un agenda ou un fichier partagé n’est relu qu’une fois qu’il a changé. Une fenêtre mise de côté ne dessine rien. Le téléphone rassemble son travail sur le réseau en une courte étape, et espace ses coups d’œil tant que rien ne se passe. Le travail qui peut attendre, comme l’entraînement du filtre anti-spam, attend que l’appareil soit en charge et au repos.

Le 11 novembre 2026, sur un ordinateur portable en usage quotidien (plusieurs adresses de courriel, des agendas, des sites gardés ouverts, le partage avec un téléphone), la fenêtre de Sioul au repos a pris 1,1 % d’un cœur du processeur, contre 3 % avec la version du 8 novembre. Son téléphone, au pas de cet ordinateur toutes les deux minutes, a pris 0,8 % d’un cœur. Avant ce travail, les 7 et 8 novembre, Android lui a compté 0,7 % de la batterie sur 16 heures hors du chargeur, et la fenêtre de l’ordinateur a pris en moyenne 3,7 % d’un cœur sur 17 heures, entre Signal et Chromium, avec 651 Mo de mémoire quand chacun des autres en prenait de 1,4 à 5,2 Go. [Les mesures, et ce qu’elles laissent de côté](install.md#resources-needed).

### Un porche entre le monde et votre attention {#a-porch-between-the-world-and-your-attention}

Rien de nouveau n’entre directement : arriver n’est pas entrer. Les courriels, les nouvelles des « messageries sécurisées » des banques et des administrations, les discussions, les appels et les SMS de votre téléphone, le courrier papier lu sur ses scans, un paiement que votre compte risque de ne pas tenir, deux événements qui vous demandent au même moment : chaque chose attend son moment sous le Porche, triée. La question n’est pas ce qui est arrivé, mais ce qui a sa place dans votre attention maintenant. Chaque courriel est d’abord vérifié : authentique ou falsifié. Les codes que vous venez de demander à un site arrivent tout de suite.

### Sans peur de se tromper {#nothing-to-be-afraid-of-getting-wrong}

Pas de compteur de non-lus, pas de pastilles, pas de rouge, pas de séries ; les nouveaux courriels arrivent sans bruit, sauf, sur un téléphone, ceux d’une personne de votre liste Passent toujours pendant « Ne pas déranger », une pause ou le temps libre ; et rien ne bouge sous vos yeux. Ce que vous déplacez, supprimez ou envoyez vous-même peut être annulé pendant dix secondes, et Sioul dit quels actes ne se rattrapent pas ([ce qu’une règle peut faire](rules.md#what-is-protected)). Les courriels falsifiés sont mis de côté, avec la raison. Rien n’est jamais payé à votre place, et rien n’est envoyé ou supprimé que vous n’ayez demandé ou réglé, par un agent d’IA compris. Les mots reçoivent le même soin : un rappel dit ce qu’il est, sans vous dire malade ni vous féliciter ; s’arrêter tôt est dit comme la chose ordinaire que c’est ; pas de gaieté forcée, pas de condescendance.

## Le logiciel garde les liens {#the-software-keeps-the-links}

La plupart des logiciels éparpillent les pièces d’une même affaire entre le logiciel de courriel, l’agenda, la liste de tâches, vos fichiers et le site de la banque, et vous laissent vous souvenir de ce qui les relie. Pourtant, vous ne vous dites jamais « maintenant, j’utilise mon logiciel de courriel » ; vous vous dites « maintenant, je m’occupe de ce client ». Sioul est construit de la seconde façon.

**Un rendez-vous, toute l’affaire.** Vous scannez une lettre de l’hôpital. Sioul la lit sur votre ordinateur et y trouve le rendez-vous : un clic le met dans votre agenda, un autre ajoute la tâche qui le prépare, où vous écrivez ses étapes (retrouver les papiers, écrire les questions) et ce qu’il faut emporter. Le bus de l’aller et celui du retour font partie du rendez-vous : Sioul sait donc quand vous devez partir et quand vous serez de retour, garde ce temps libre, place les étapes avant votre départ, et déplace les bus quand le rendez-vous bouge. Le rendez-vous ouvre sa lettre, ses étapes et ses trajets, et chacun d’eux l’ouvre. La facture qui suit, lue sur sa propre lettre, est rapprochée du paiement sur votre compte.

L’argent fonctionne de la même façon : la page Budgets suit chaque compte d’un revenu au suivant, et chaque paiement garde le courriel, la facture ou la lettre qui l’a annoncé à côté de la ligne de votre banque. Une affaire que vous suivez des mois, une déclaration d’impôts, un bail, le travail pour un client, peut être un projet : ses courriels lui arrivent tout seuls, et il pose ses tâches, ses événements, ses notes et ses personnes sur une ligne de temps.

## Votre administratif reste utilisable sans Sioul {#your-admin-stays-usable-without-sioul}

L’interopérabilité est le socle de Sioul. Vos courriels restent sur votre serveur de courriel, votre agenda et vos contacts sur votre serveur d’agendas et de contacts, vos notes dans un dossier de fichiers Markdown, vos papiers et vos courriers sous forme des fichiers PDF et des images qu’ils sont : tout programme qui parle ces normes les ouvre, avec Sioul ou sans lui. Ce que Sioul y ajoute, ses propres lignes dans ces fichiers et ses propres fichiers à côté, est du texte simple que vous pouvez lire et sortir, même si les autres programmes n’agissent pas d’après lui. Sioul ne rassemble que la gestion de votre administratif et les liens entre les choses, dans une même application sur chaque système que vous utilisez, avec moins de parties sur un téléphone ([Les limites selon le système](compatibility.md#platform-limits)). Ses extensions changent des services fermés, comme l’emploi du temps d’un établissement scolaire ou les réservations d’un salon, en agendas et en carnets d’adresses ordinaires, que vous pouvez partager avec des personnes qui n’utilisent pas Sioul. Ce qui ouvre chaque type de données, et les quelques endroits où ce n’est pas encore vrai : [Votre administratif reste utilisable sans Sioul](without-sioul.md)

## Vos proches {#your-people}

Les démarches se font aussi pour d’autres : un enfant, un parent que vous aidez, un ou une partenaire. Sioul est fait pour les personnes qui les portent pour d’autres, ou seules, ou les deux : les parents seuls avec leurs enfants, les personnes autistes, avec un TDAH ou les deux, les indépendants.

- **Une page pour chacun de vos proches**, dans Contacts : ses papiers et où en est chacun, ses agendas, ses lettres, les budgets et les sites que vous tenez pour cette personne. La carte d’identité d’un enfant, le dentiste, la lettre de l’école et l’argent de poche, au même endroit.
- **La part de l’autre parent, sans score** : chaque événement d’un enfant dit qui s’en charge ; **Qui fait quoi** ne compte jamais qui en a fait le plus.
- **Le relais** : à 16 et à 18 ans, une ligne dit ce qui revient à l’enfant, avec ce que Sioul garde à son sujet, prêt à lui être remis.
- **L’argent du travail à part** : les budgets du travail se montrent dans vos heures de travail, et une part de chaque paiement peut être mise de côté pour la déclaration.
- **Toute la sortie comptée** : le temps de vous préparer, d’y aller et d’en revenir.

Vos proches restent sur vos propres appareils, jamais écrits dans une fiche de contact, chacun fermé aux agents d’IA tant que vous ne l’ouvrez pas ; et Sioul ne surveille personne. [Sioul pour les parents](for-parents.md) · [Pourquoi cela fonctionne ainsi](contacts.md#why-it-works-this-way) · [Ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html#who-the-findings-are-about)

## Travailler à son compte {#working-for-yourself}

Indépendants, consultants, micro-entrepreneurs : le travail que vous vendez et les démarches qu’il entraîne vivent dans la même fenêtre, du premier courriel du client à la facture payée.

- **Un projet par client**, dont les courriels lui arrivent tout seuls : par le domaine ou les adresses du client, par des mots d’un objet ou du nom d’une pièce jointe.
- **Le temps compté pendant le travail**, par le minuteur de concentration, ou en quelques touches pour une réunion ou un appel : `1h30`. Le même relevé apprend au plan [combien de temps prennent les choses](time.md#how-long-things-take).
- **Ce qui reste à facturer**, pour chaque projet, en heures et en argent, toujours en vue.
- **La facture faite de votre temps** : un brouillon avec une ligne par tâche au taux du projet, toute autre ligne à côté, et ce que demande la loi de votre pays dit avant que vous l’émettiez ; des numéros qui ne sautent ni ne se répètent, les mentions que demande cette loi (en France, « EI » après votre nom), un PDF/A-3 qui porte sa facture électronique Factur-X, gardé tel qu’émis et envoyé depuis Sioul ; puis l’argent attendu dans votre budget jusqu’au paiement.
- **Un tableur pour votre comptable**, et le même temps et les mêmes factures sur votre ordinateur de bureau et votre portable, scellés de bout en bout.

Pas d’outil de suivi du temps, de feuille d’heures ni de service de facturation à côté, et pas d’abonnement : vos clients et vos factures restent dans vos propres fichiers. [Sioul pour les consultants et indépendants](clients.md)

<figure markdown="span">
  [![La page Projets : Chercher et Filtres au-dessus de trois projets à gauche, chacun avec son ⋮ : Médiathèque des Fougère…, choisi (« Médiathèque des Fougères · 5 tâ… »), Concert d’hiver (« une tâche ouverte ») et Impôt sur le revenu 2026 (« En attente · 3 tâches ouvertes »). Le premier est ouvert à droite, avec Modifier et ⋮ : sous son titre, Médiathèque des Fougères — site web, « Pour un client · Médiathèque des Fougères · 55,00 € de l’heure » ; Où en sont les choses, sa Prochaine étape « Esquisser deux mises en page pour l’accueil », En attente de « Facturer la médiathèque pour l’étape maquette · Attend « Envoyer la maquette à Iris ». », Prochaine date « Facturer la médiathèque pour l’étape maquette · Date demandée », avec son jour ; « Ses autres notes et fichiers (2) », replié ; Tableau, Liste, Gantt, Noter du temps et Faire la facture ; « 5 tâches ouvertes, 2 faites », puis le temps noté et le temps à facturer, avec son montant ; le lien Gardé des agents d’IA ; « Fiche client : Une entreprise · France · 904 123 452 · compta@fougeres.example.com », avec Fiche client… ; « Les courriels qui arrivent ici tout seuls », replié ; Factures, nº 2026-001 avec son jour et 990 €, Payée cochée, avec Imprimer à nouveau ; Sur une ligne de temps, À venir : « Facturer la médiathèque pour l’étape maquette » et son jour ; en bas, Ajouter, Lier à…, Liens avec 24, et Supprimer grisé.](../assets/screens/fr/projects.png){ loading=lazy }](../assets/screens/fr/projects.png "Ouvrir l’image en grand")
  <figcaption>Le projet d’un client : ses tâches, son temps, ses courriels et ses factures, sur une ligne de temps.</figcaption>
</figure>

## Quand les forces changent {#when-capacity-changes}

Sioul a d’abord été pensé pour les personnes nommées en haut de cette page ; les mêmes besoins viennent avec des repas irréguliers, avec le soin d’un proche, avec une mauvaise passe.

L’anxiété administrative n’est pas de la paresse : repousser une lettre protège votre humeur, pour le moment (Sirois & Pychyl 2013). Et la charge administrative pèse le plus sur les personnes à qui il reste le moins de ressources, fonctions exécutives et santé comprises (Christensen et al. 2020) : les personnes qui déclarent un TDAH, de l’anxiété ou une douleur chronique trouvent plus lourdes les règles des impôts et des aides aux études, et celles avec un TDAH ou une douleur perdent plus souvent l’aide (Bell et al. 2023). Sioul part de ce que peut tenir une journée, qui change, et non d’un diagnostic : il n’en demande aucun, et ne devine rien de votre état. Vous dites ce que vous pouvez faire, et il s’organise autour.

Les personnes avec un handicap ou une maladie de longue durée travaillent plus souvent à leur compte que les autres (U.S. Bureau of Labor Statistics 2026), et des études relient le TDAH au travail indépendant (Verheul et al. 2016) ; certaines disent avoir quitté des emplois qui refusaient de s’adapter à elles (Adams et al. 2019). Travailler à son compte apporte l’administratif qu’un employeur ferait autrement, justement du plus dur : devis et factures, impôts, cotisations, clients, banque. Sioul porte donc aussi une petite activité ([plus haut](#working-for-yourself)).

## Dans la fenêtre {#in-the-window}

<div class="grid cards" markdown>

-   :lucide-inbox:{ .lg .middle } __Le Porche__

    ---

    Les nouveaux courriels de toutes vos adresses, vérifiés et triés en files ; les appels, les SMS, le courrier, l’argent et les sites que vous gardez, chacun dans sa section ; les codes que vous avez demandés, tout de suite.

    [Le Porche](porch.md)

-   :lucide-list-checks:{ .lg .middle } __Une seule étape suivante__

    ---

    L’étape à faire maintenant, et pourquoi ; la journée organisée autour de vos repas et de vos rendez-vous. On vous aide à commencer, et s’arrêter compte.

    [Les tâches](tasks.md)

-   :lucide-sunrise:{ .lg .middle } __Des heures fixées d’avance__

    ---

    Le travail, vos démarches, les loisirs, les repas et le sommeil, le temps libre et « C’est trop ». Chaque adresse, chaque site, chaque budget et chaque tâche appartient à un ou plusieurs de ces moments ; le reste attend, hors de vue. Pendant le sommeil, seul ce que vous laissez passer dérange, comme vos médicaments.

    [Les heures](hours.md)

-   :lucide-heart-pulse:{ .lg .middle } __Repas, repos, médicaments__

    ---

    Les repas, les siestes et la nuit gardés libres dans votre plan, et déplacés pour un jour d’un geste. Chaque médicament rappelé une fois ; quand Sioul ne peut pas savoir s’il a été pris, il le dit. Rien sur la nourriture : ni portions, ni chiffres, ni « manqué ».

    [La santé](health.md)

-   :lucide-folder-open:{ .lg .middle } __Tout relié__

    ---

    Les courriels de toutes vos adresses en une liste, les SMS et les appels de votre téléphone, agenda, contacts et proches, notes, projets, temps et factures, budgets et comptes bancaires, papiers, courrier papier lu et rangé, médicaments, et les sites que vous devez consulter.

    [La fenêtre](first-steps.md#the-window)

-   :lucide-house:{ .lg .middle } __À vous__

    ---

    De simples fichiers et vos propres comptes. Ce que vos appareils partagent passe scellé de bout en bout, par un dossier que votre propre application de synchronisation transporte. Aucun serveur à nous.

    [Partager entre vos appareils](sharing.md)

</div>

<div class="grid" markdown>

<figure markdown="span">
  [![La page Tâches sur « Maintenant » : une étape, les raisons pour lesquelles elle vient maintenant et à peu près combien de temps elle prend, avec des boutons pour la commencer, la marquer faite, la temporiser, voir ses détails ou dire ce qui la rend difficile.](../assets/screens/fr/tasks-now.png){ loading=lazy }](../assets/screens/fr/tasks-now.png "Ouvrir l’image en grand")
  <figcaption>Tâches : une étape suivante, et pourquoi.</figcaption>
</figure>

<figure markdown="span">
  [![La page Sites : à gauche, les sites de ces heures-ci (une discussion, avec un point pour ses nouvelles, et les appels vidéo), puis ceux des autres heures (une banque, les impôts, une caisse d’assurance maladie), en grisé, et dessous Épingler un site et Sites courants.](../assets/screens/fr/sites.png){ loading=lazy }](../assets/screens/fr/sites.png "Ouvrir l’image en grand")
  <figcaption>Sites : messageries sécurisées et discussions, connectées une fois.</figcaption>
</figure>

<figure markdown="span">
  [![La page Budgets sur son Aperçu : chaque compte en phrases jusqu’à son prochain revenu (s’il couvre chaque paiement, le reste à vivre, ce qui manquerait sans lui), le solde à venir en ligne en escalier, puis chaque budget en mots : ce qui est payé, ce qui reste à venir, ce qui est arrivé, et comment il devrait finir.](../assets/screens/fr/budgets.png){ loading=lazy }](../assets/screens/fr/budgets.png "Ouvrir l’image en grand")
  <figcaption>Budgets : chaque compte jusqu’à son prochain revenu, dit en mots.</figcaption>
</figure>

<figure markdown="span">
  [![L’onglet Heures de la page Paramètres : le fuseau horaire, puis les heures de travail et les heures pour vos démarches, chaque jour de la semaine coché ou non, d’un début à une fin.](../assets/screens/fr/settings-hours.png){ loading=lazy }](../assets/screens/fr/settings-hours.png "Ouvrir l’image en grand")
  <figcaption>Heures : travail, démarches.</figcaption>
</figure>

</div>

## Un acte de soin {#an-act-of-care}

Sioul est la contrepartie en actes d’un livre du même auteur, *La conception et l’ingénierie malgré l’open-source* ([gratuit, en PDF et en EPUB](https://editions.aurelienpierre.com/concevoir/)). Sa conclusion emploie « un mot que l’ingénierie ne prononce jamais : concevoir, c’est prendre soin ». Le livre décrit aussi ce qui arrive aux moins armés : « On conscrit d’abord tout le monde à l’ordinateur, pour des tâches qui se faisaient bien sans lui ; puis on met techniquement en échec les moins équipés ; puis on leur fait porter la faute. » C’est dans les démarches du quotidien que cela arrive le plus, et c’est là que Sioul applique la méthode du livre. Une seule épreuve décide de tout ce qu’on lui ajoute : est-ce que cela enlève du travail à la personne, au lieu de le déplacer ailleurs ?

Le même raisonnement décide de [la façon dont Sioul est construit](how-it-is-built.md). Vos données restent sur vos appareils, dans de simples fichiers et des formats ouverts, et dans vos propres comptes. Vos notes sont un dossier de fichiers Markdown qu’Obsidian et Nextcloud Notes lisent comme les leurs ([Les notes](notes.md#the-same-folder-as-obsidian-and-nextcloud-notes)). Ce qui passe d’un appareil à l’autre voyage scellé, par un dossier que votre propre application de synchronisation transporte. Il n’y a pas de serveur à nous, et rien ne parvient au développeur. Le code est un logiciel libre, sous licence GPL. Un outil fait pour alléger le poids de la machinerie administrative ne peut pas, sans se contredire, vous attacher à un service que vous ne pourriez pas quitter : comme le dit le livre, « un outil sert son utilisateur, ou il le trahit ».
