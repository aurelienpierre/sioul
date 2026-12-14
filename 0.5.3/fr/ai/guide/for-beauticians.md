
# Sioul pour les esthéticiennes {#for-beauticians}

« L’agenda de mon salon vit dans Planity, mes cartes cadeaux se vendent par courriel, et mon stock vit dans ma tête. »

Sioul lit les rendez-vous et les clients d’un salon Planity dans un agenda et un carnet d’adresses à vous, tient le compte de ce que vous utilisez et revendez, et fait de chaque carte cadeau vendue par courriel une tâche qui prévoit ce qu’elle utilise. Cette page relie les places qui le font en une mise en place et une journée ; chaque étape finit par la page qui dit le reste.

## La mise en place, une fois {#set-it-up}

!!! note "Une extension indépendante, pas encore éprouvée"
    L’extension Planity n’est pas celle de Planity : c’est un client indépendant, non officiel, en lecture seule, que Planity ne fait ni ne prend en charge, et un changement chez Planity peut l’arrêter jusqu’à ce qu’une nouvelle version suive. Ses auteurs l’ont essayée contre des réponses enregistrées ; elle tourne avec un vrai compte Planity Pro, sur un ordinateur et un téléphone, depuis le 26 novembre 2026. [Ce qui est construit, et jusqu’où c’est essayé](status.md#extensions)

1. **Les rendez-vous et les clients de Planity.** Paramètres ▸ Extensions ▸ **Rendez-vous Planity (non officiel)** ▸ **Activer**. Son formulaire, celui de Sioul, demande l’e-mail Planity Pro du salon, son mot de passe, et son **Lien iCal privé**, dont le formulaire dit où le trouver dans Planity Pro ; seuls un jeton pour renouveler la connexion et ce lien sont gardés, jamais le mot de passe. Puis l’agenda où vont les rendez-vous, et le carnet d’adresses où vont les clients. Les rendez-vous arrivent en lecture seule, les deux dernières années et les cent vingt jours à venir, chacun avec ses prestations comme catégories (« Planity, Coupe, Couleur ») et relié à la fiche de son client ; les clients des rendez-vous récents arrivent avec leur téléphone et leur e-mail, et Sioul ne fait qu’ajouter à ce carnet d’adresses, sans jamais supprimer une fiche. [Les extensions](settings.md#extensions)
2. **À qui il est, à quoi il sert, et occupé.** L’agenda des rendez-vous est à vous, pour le travail, et ses événements comptent comme votre temps occupé, comme l’extension le suggère : le plan garde le temps de vos rendez-vous et place vos démarches dans les creux, et leurs rappels attendent vos heures de travail. Les trois sont sur sa ligne dans Agenda ⚙ ▸ Vos agendas. [Plusieurs agendas](agenda.md#several-agendas)
3. **Vos heures sont celles du salon** : dans **Paramètres ▸ Heures**, vos heures de travail comme ses heures d’ouverture, et un après-midi pour vos propres démarches. [Les heures](hours.md)
4. **Les clients qui appellent.** Leurs fiches sont dans l’un de vos carnets d’adresses : ce sont vos contacts, et leurs appels suivent la règle habituelle de vos contacts, dans **Paramètres ▸ Ce qui vous joint**, sur chaque téléphone qui filtre les appels. [Ce qui vous joint](notifications.md#by-person), [Les appels](calls.md)
5. **Votre stock.** **Stocks** ▸ **Nouvel article** : les cartes cadeaux imprimées d’avance, les enveloppes, les timbres ; les produits que vous revendez, avec un **Prix de revente, à l’unité** ; ce que vous consommez (cire, coton), dans son unité. Le **Seuil** dit quand il est bas ; **Acheté d’habitude par**, combien en apporte une commande. [Les stocks](supplies.md)
6. **Une carte cadeau vendue par courriel devient une tâche.** Un projet « Cartes cadeaux » ; sur sa page, **Les courriels qui arrivent ici tout seuls** ▸ un bloc sur l’expéditeur de la boutique et les mots de l’objet de sa vente (« New sale »), puis **⋮ ▸ Faire une tâche de chaque courriel…** : « Envoyer une carte cadeau », demandée trois jours ouvrés après la vente. Depuis le courriel d’une vente, **⋮ ▸ Faire une tâche des courriels comme celui-ci…** fait tout dans un seul formulaire, avec ses articles (une carte, une enveloppe, un timbre), comptés comme prévus aussitôt. Seul un courriel dont l’expéditeur est prouvé fait une tâche ; le bloc et sa tâche sont aussi des règles de la page **Règles**. [Une tâche de chaque courriel](projects.md#a-task-of-each-message), [Les règles](rules.md)
7. **Quand les cartes baissent**, « Réapprovisionner : Cartes cadeaux » est créée une fois, dans la liste choisie dans **Stocks ⚙** ; cochée faite, elle demande combien en sont arrivées. [Quand l’un baisse](supplies.md#when-one-runs-low)

## Ce qu’il ne faut pas écrire là où un serveur le lit {#what-not-to-write}

Une allergie, une réaction de la peau ou une contre-indication que vous notez sur un client est une donnée de santé ([Ce qui est une donnée de santé](health-data.md#what-counts)). Les notes d’une fiche de contact et la description d’un événement sont lues en clair par le serveur qui les garde, et l’extension Planity apporte la note de chaque réservation dans son événement : n’écrivez rien de cela là, ni dans les notes de Planity ni dans celles de Sioul. Sioul n’a pas encore de dossier client dans sa fenêtre.

## Une journée avec Sioul {#a-day-with-sioul}

Camille, esthéticienne dans un salon inventé d’Exempleville, prend ses rendez-vous dans Planity et vend des cartes cadeaux sur le site du salon.

- **8 h 45.** **Ce qui vient** : les rendez-vous du jour dans l’agenda de Camille, chaque fiche disant « Vient de Planity » ; les creux entre eux sont du temps libre que le plan peut utiliser.
- **9 h**, le salon ouvre. Dans la nuit, trois « [New sale] Gift card 50 € » sont arrivés : trois tâches « Envoyer : Gift card 50 € », chacune demandée trois jours ouvrés plus tard, chacune prévoyant une carte, une enveloppe et un timbre. **Stocks** dit « Cartes cadeaux : épuisé », de la même couleur calme que le reste, et « Réapprovisionner : Cartes cadeaux » est dans sa liste.
- **11 h 30**, une demi-heure libre. **Maintenant** donne l’une des cartes cadeaux ; le courriel de la vente est à une pression dans ses liens, avec tout ce qu’il faut imprimer. **Fait** : « Utilisé : 1 Cartes cadeaux, 1 Enveloppes, 1 Timbres. »
- **14 h.** Une cliente qui a réservé par Planity appelle : le téléphone sonne, puisqu’elle est l’un des contacts de Camille.
- **19 h**, le salon ferme. **Travail fini pour aujourd’hui** ; les rendez-vous de demain attendent les heures de travail, et aucun ne rappelle quoi que ce soit le soir.

## Ce que Sioul ne fera pas pour vous {#what-sioul-will-not-do}

- Prendre, déplacer ou annuler un rendez-vous Planity : l’extension lit, et rien ne repart vers Planity ([Un agenda qu’une extension remplit](without-sioul.md#a-calendar-an-extension-fills)).
- Envoyer aux clients des rappels ou des SMS.
- Encaisser un paiement.
- Garder les allergies, réactions de la peau ou contre-indications d’un client dans une fiche ou un événement (plus haut).

## Pas encore là {#not-there-yet}

- **Un dossier client** dans la fenêtre, pour des notes sur un client qu’aucun serveur ne lit.
- **Quelle carte cadeau a servi** à quel rendez-vous.
- **Essayé pour de vrai** : une règle qui fait des tâches, avec le courriel d’une vraie vente.
