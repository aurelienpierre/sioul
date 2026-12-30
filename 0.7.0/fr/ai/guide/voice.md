
# La voix : lire à voix haute et transcrire {#voice}

!!! warning "Pas encore construit"
    Ce que cette page décrit n’est pas encore dans Sioul : aucune version ne l’a, et rien n’en paraît dans la fenêtre. La page dit ce qui est prévu.

## En bref {#in-short}

Sioul lit à voix haute ce que vous montrez, avec une voix qui tourne dans Sioul, et transcrit les messages vocaux qu’il tient, sur vos propres appareils. Il ne parle jamais de lui-même, ne dit jamais un code, un mot de passe, un lien de connexion ni un numéro de compte, de carte ou de sécurité sociale, et aucun son ne part vers un service en ligne.

## Le régler {#set-it-up}

1. **Paramètres ▸ Voix**, sur chaque appareil : ses voix et ses moteurs sont les siens.
2. **Lire à voix haute** : une ligne par langue que vous lisez, avec sa voix, sa taille et **Écouter**, qui dit une phrase. **Autres moteurs…** liste les autres voix de cette langue, chacune avec sa taille et ce qui est publié sur elle, avec **Télécharger** ou **Retirer**. Puis la vitesse, de 0,8 à 1,5 fois ; sur un téléphone, **Le bouton Lecture du casque ou du volant lit les nouveautés**, éteint au départ.
3. **Transcrire** : son interrupteur, éteint tant que vous ne l’allumez pas ; une ligne par langue avec ses moteurs, le premier d’abord, les autres comme deuxièmes avis ; et **Départager avec l’assistant en ligne**, éteint ([Plusieurs moteurs, un seul texte](#several-engines-one-text)).
4. **Chaque modèle est un téléchargement que vous lancez** : sa taille est dite d’abord, il attend le Wi-Fi sauf si vous dites autrement, et son fichier est vérifié avant usage. Sur un ordinateur, la transcription passe par faster-whisper, installé avec Python (`pip install faster-whisper`), et par le dossier de ses modèles, nommé dans Paramètres ▸ Voix ; Sioul ne télécharge jamais un modèle de lui-même.

Les voix d’abord proposées : `siwis` de Piper pour le français, une voix Piper pour l’anglais (63 Mo chacune), celle de toute autre langue la première fois que vous demandez à l’entendre. Les moteurs qui transcrivent : sur un ordinateur, `large-v3` de Whisper, avec le Whisper réglé pour le français comme deuxième avis ; sur un téléphone, `small` de Whisper d’un geste (190 Mo) et `large-v3-turbo` pendant la charge (574 Mo). Une autre voix ou un autre moteur est une ligne de **Autres moteurs…** : aucun n’est parfait, donc aucun n’est figé.

## Lire à voix haute {#reading-aloud}

- **Lire à voix haute**, dans le menu d’un message, d’une conversation, d’un courriel, d’une note, d’une tâche, d’un événement ou de la journée, le lit ; sur [Conversations](texts.md), il lit chaque nouveau message. Tout le reste se lit par sa fiche, son titre puis ses champs. Sur un ordinateur, il est aussi dans la palette (Ctrl+K).
- **Sur un téléphone**, lancez-le avant de conduire, ou épinglez le raccourci **Lire les nouveautés** sur votre écran d’accueil. L’écran peut s’éteindre. Le son va où Android envoie les médias : le Bluetooth de la voiture, un casque, le haut-parleur.
- **Les boutons** : Lecture et Pause (une pause reprend au début de la phrase coupée), Suivant (la chose suivante), Précédent (cette chose de nouveau ; deux fois, la précédente), Arrêt. Les mêmes sur un casque, sur le volant, sur la notification de lecture de l’écran verrouillé (qui dit « Lecture en cours », jamais de qui sont les mots), sur un bouton de la ligne d’état qui n’existe que pendant une lecture, et sur les touches multimédia d’un clavier.
- **Elle se met en pause pour de bon** quand le son passerait au haut-parleur : un casque débranché, la voiture quittée. Un appel, une consigne de navigation ou le son d’une autre application la met en pause ; elle reprend après une courte interruption.
- **Ce qu’elle dit** : d’une conversation à l’autre, la plus récente d’abord, dans une conversation l’ordre où elle a été écrite ; l’auteur et l’heure une fois par série ; jamais un nombre ; dans une lecture d’ensemble, seulement ce que le Porche montrerait maintenant. Un courriel se lit sans sa citation, sa signature ni l’adresse d’un lien (« un lien vers laposte.fr »). Ce qui a été entendu jusqu’au bout est marqué lu ; ce qui a été coupé reste non lu.
- **Jamais dit à voix haute** : un code, un mot de passe, un lien de connexion, un numéro de compte, de carte ou de sécurité sociale, quoi qu’ouvrent Paramètres ▸ Agents d’IA ; un message qui est un code se dit par son en-tête seul (« Un code de votre banque. Il est à l’écran. »). Un code prononcé dans un message vocal est du son, et se joue tel quel.
- **Pas à voix haute**, dans le même menu, sur une conversation, la fiche d’une personne ou un projet : une lecture d’ensemble n’en dit alors que qui a écrit et quand ; montré directement, il est lu.
- **Les abréviations** se disent en entier, d’après la liste **Lecture à voix haute** de Paramètres ▸ Mots.
- Chaque chose est lue par la voix de sa langue, sinon par celle de l’interface. **Lire à voix haute** et **Arrêter la lecture** ne prennent une touche qu’une fois que vous leur en donnez une, dans Paramètres ▸ Touches.

## Transcrire {#writing-down}

- **Sous un message vocal**, ses mots, avec une ligne discrète : « transcrit, peut contenir des erreurs ». Le son est à un toucher, joué sur place. Un message vocal que votre opérateur envoie par courriel, un son joint à un courriel, le son d’un message multimédia, une note vocale de Signal ou de WhatsApp dans Conversations, un son de vos notes : chacun reçoit ses mots.
- **Quand** : une fois **Transcrire** allumé, l’ordinateur transcrit de lui-même un son de dix minutes ou moins dans la minute qui suit son arrivée ; un son plus long, et ce qui est arrivé avant que vous l’allumiez, d’un geste : **Transcrire**. Sur un téléphone, **Transcrire** sous un son le transcrit en quelques secondes, et le grand modèle le transcrit de nouveau pendant que le téléphone charge. Une transcription parvient à vos autres appareils avec son message.
- **Depuis une autre application**, sur un téléphone : partagez un message vocal vers **Transcrire avec Sioul**. Il est transcrit aussitôt, sur une fiche avec son lecteur ; Ajouter ▸ en fait une note ou une tâche. Le téléphone le garde trente jours, pour que le même son arrivé plus tard dans une conversation retrouve ses mots.
- **Un mémo vocal** de la page Notes devient une note écrite à côté de son son, le mémo sous les mots ([Les notes](notes.md)). Un enregistrement que vous avez déposé dans vos notes n’est transcrit que d’un geste.
- **Sur un téléphone, la dictée** dans tout champ est celle de votre clavier : elle écrit dans les champs de Sioul comme dans ceux de toute application.

### Plusieurs moteurs, un seul texte {#several-engines-one-text}

Quand plus d’un moteur a entendu un son, leurs versions sont comparées mot à mot. Là où elles s’accordent, le mot est sûr. Là où elles diffèrent : un nom de vos fiches l’emporte, les chiffres restent ceux qu’a entendus le plus gros modèle, et à trois versions la majorité l’emporte. Ce qui reste disputé peut être départagé par un modèle de l’[assistant](assistant.md) : un modèle local, ou un modèle en ligne seulement une fois **Départager avec l’assistant en ligne** allumé, qui envoie les phrases disputées, masquées, jamais le son, jamais pour une personne ou un projet fermé aux agents. Avec plusieurs modèles, chacun choisit et la majorité l’emporte. Un modèle ne fait que choisir parmi ce qu’ont entendu vos moteurs : il ne peut ajouter aucun mot. Sans aucun, la comparaison seule décide.

**Un doute est un soulignement pointillé**, rien d’autre. Un toucher montre ce qu’a entendu chaque moteur (« large-v3 : Quimper », « small : Campaire »), chacun avec **Garder**, qui en fait votre correction. Le menu de la transcription a **Copier**, **Corriger…**, **Versions…** (le texte entier de chaque moteur) et **Transcrire à nouveau**, qui lance maintenant ce qui attendrait sinon : un modèle plus gros, les deuxièmes avis, le modèle qui départage. Les deuxièmes avis tournent quand l’ordinateur n’a rien d’autre à faire, un modèle à la fois.

**Rien n’agit sur une transcription.** Aucun lien n’est fait d’un numéro ou d’une adresse entendus, aucune règle ne la lit, et un code entendu n’est pas pris pour un code. Elle se cherche comme les mots d’un message, scellée comme son message, et va là où va son message ; un message que son auteur supprime emporte sa transcription avec lui.

## Les agents d’IA {#ai-agents}

Un agent lit une transcription avec son message, masquée comme le sont les mots du message, et laissée de côté avec lui quand son message est fermé aux agents. Quand vous le demandez, il écrit votre correction ou demande une transcription, chaque fois dit dans la fenêtre avec **Annuler**. Aucun outil ne fait parler Sioul.

## Pourquoi cela marche ainsi {#why-it-works-this-way}

Une voix atteint tous ceux qui sont à portée d’oreille, et Sioul ne peut pas savoir qui est là : il ne parle donc que quand vous le demandez, ne dit que ce que vous montrez, se met en pause quand le son passerait à un endroit plus bruyant, et ne dit jamais un secret qui sert à lui seul.

Aucun moteur n’est parfait : le meilleur français publié a environ un mot faux sur vingt en lecture propre, et une note vocale dans la rue fait pire. Faire voter des moteurs, comme le fait ROVER (Fiscus 1997), bat souvent chacun d’eux ; mais un vote peut nuire quand les moteurs sont inégaux ou le son mauvais, et un modèle de langage qui réécrit librement invente et corrige trop (Kumar et Sachdeva 2026), alors qu’un modèle qui lit les désaccords des versions peut battre le vote (Prakash et al. 2025). Le vote vient donc d’abord, un nom que vous connaissez l’emporte, les chiffres ne sont jamais devinés, et un modèle ne peut que choisir parmi ce qu’ont entendu vos moteurs.

??? info "Sources"
    - J. G. Fiscus, « A post-processing system to yield reduced word error rates: Recognizer Output Voting Error Reduction (ROVER) », atelier de l’IEEE sur la reconnaissance de la parole, 1997, <https://www.nist.gov/publications/post-processing-system-yield-reduced-word-error-rates-recognizer-output-voting-error>, son résumé lu le 28 décembre 2026.
    - Kumar et Sachdeva, « RECOVER », arXiv 2603.16411, <https://arxiv.org/html/2603.16411>, lu le 28 décembre 2026.
    - Prakash et al., « Better Pseudo-labeling with Multi-ASR Fusion and Error Correction by SpeechLLM », Interspeech 2025, <https://www.isca-archive.org/interspeech_2025/prakash25_interspeech.pdf>, lu le 28 décembre 2026.
    - L’article de l’Open ASR Leaderboard, tableau 4 (le français), <https://arxiv.org/html/2510.06961>, lu le 28 décembre 2026.

## Côté technique {#for-technical-readers}

- **Les moteurs sont des greffons** : un lecteur (des phrases et une langue en entrée, du son brut en sortie) et un transcripteur (un son en entrée ; des mots avec leurs temps, la langue entendue et une confiance par mot en sortie). Quatre adaptateurs : sherpa-onnx (les voix de Piper et les modèles de reconnaissance exportés en ONNX, dans Sioul), whisper.cpp (dans Sioul, sur un téléphone d’abord), faster-whisper (un programme enfant sur un ordinateur, le son par son tuyau, jamais un fichier en clair, `HF_HUB_OFFLINE=1`), et tout programme qui parle les mêmes lignes. Les modèles sont un catalogue, chacun avec les adresses, les tailles et les empreintes fixées de ses fichiers ; aucun n’est nommé ailleurs dans le code, et aucun n’est en ligne.
- **Par appareil**, dans `[device.<id>.voice]` : `speak` par langue, `transcribe` par langue, le premier moteur d’abord.
- **Une transcription** est une ligne par version d’un moteur (ses mots, ses temps, ses confiances, son modèle) et une pour le texte fait d’elles (`reconciled`, avec ses doutes), scellées et complétées comme le sont les SMS, dans la partie du partage où voyage son son. Sioul joue lui-même le son qu’il fait, si bien que les boutons multimédia l’atteignent ; rien de ce qui est dit n’est gardé.
- **En ligne de commande** : `sioul say <address>` affiche ce qui serait dit, `sioul voice engines` liste le catalogue et ce qui est installé, `sioul transcribe <file>` transcrit un son.
