
# L’assistant : Claude, ChatGPT ou un modèle local dans Sioul {#assistant}

!!! warning "Pas encore construit"
    Ce que cette page décrit n’est pas encore dans Sioul : aucune version ne l’a, et rien n’en paraît dans la fenêtre. La page dit ce qui est prévu.

## En bref {#in-short}

Dans la carte **Assistant**, vous écrivez ce que vous voulez avec vos propres mots, « Décale le piano à 16 h et mets les courses avant le rendez-vous de ce soir. », et un modèle agit sur votre Sioul par les mêmes outils qu’un [agent d’IA](ai-agent.md) extérieur, avec les mêmes limites : il atteint ce qu’ouvre Paramètres ▸ Agents d’IA, n’envoie ni courriel ni SMS, ne change aucun rendez-vous avec d’autres, ne déplace pas d’argent. Chaque changement est une ligne avec **Annuler**. Il répond quand vous écrivez, et ne parle jamais le premier.

## Le régler {#set-it-up}

1. **Une clé, sur chaque appareil** : **Comptes ▸ Vos comptes ▸ Fournisseurs d’IA**, une ligne pour Anthropic et une pour OpenAI, chacune un champ secret gardé dans le trousseau de cet appareil ; **Depuis Bitwarden…**, dessous, le remplit. L’enregistrer demande une fois au fournisseur sa liste de modèles, puis dit « Clé acceptée », ou pourquoi non. La lecture par l’IA des adresses protégées se sert de la même clé d’Anthropic, au même endroit. Une clé ne voyage jamais : donnez-la sur chaque appareil.
2. **Ou un modèle local** : un serveur sur cet ordinateur ou sur votre propre réseau (Ollama, le serveur de llama.cpp, LM Studio, vLLM), son adresse dans le ⚙ de l’assistant. Rien ne quitte vos appareils et rien n’est facturé. Sioul propose les modèles que liste le serveur, jamais un modèle qu’Ollama fait tourner dans son nuage (`OLLAMA_NO_CLOUD=1` l’arrête), et ne prend qu’une adresse de cet appareil ou d’un réseau privé.
3. **L’ouvrir** : son bouton dans la ligne d’état, ++f7++, ou la palette (Ctrl+K). Les deux se montrent une fois une clé donnée sur l’appareil, ou un modèle local réglé, et tant que **Agents d’IA** est activé.
4. **Son ⚙**, trois choses : ce qui quitte votre appareil, dit une fois ([plus bas](#what-leaves-your-device)) ; le modèle, un seul menu déroulant (Claude Opus 5.6 au départ ; Claude Sonnet 5.6, Haiku 5.5, Fable 5.2 ; GPT-6.2 Sol de ChatGPT, GPT-6.3 Astra, GPT-6.1 Terra, GPT-6 Luna ; sous **Local**, les modèles de votre serveur) ; et « Ce mois-ci : ≈ 3,20 $ » avec le plafond, 20 $ par mois sur cet appareil au départ, à changer ou à effacer. Fixez aussi une limite de dépense dans la console de votre fournisseur : aucune erreur de Sioul ne peut la dépasser.

Sur Claude Opus 5.6, une question courte coûte environ 0,16 $, un tri des courriels du matin environ 0,49 $. Le fournisseur et le modèle sont nommés en haut de la carte à tout moment (« Claude · Opus 5.6 »).

## S’en servir {#using-it}

- **Écrivez**, puis **Envoyer** ou Ctrl+Entrée ; Entrée fait une nouvelle ligne. Pendant qu’il travaille, le bouton dit **Arrêter** ; Échap l’arrête aussi, sinon ferme la carte.
- **La fiche en vue** : quand une fiche est ouverte, une pastille au-dessus du champ la nomme (« Piano × »), et votre message suivant la porte : « décale-la à 16 h » n’a besoin d’aucun nom. × la retire. Une chose fermée aux agents n’a pas de pastille.
- **Chaque changement est une ligne** : « Tâche modifiée : Piano, à 16:00 · Annuler » ; défait, « Défait ». Annuler tient tant que ce qu’il a changé est tel que le modèle l’a laissé. Les lectures se replient en une ligne (« 3 lectures · Agenda, Tâches »), un appui les déplie ; un appel que Sioul a refusé dit « Refusé par Sioul ». Sur la dernière ligne d’un tour qui a changé plusieurs choses, **Annuler ce tour** les reprend toutes, de la plus récente à la plus ancienne.
- **Une chose qu’il nomme** ouvre sa propre fiche, avec « ‹ Assistant » en haut pour revenir. Fermer la carte ne perd rien : un tour en cours continue, et ses changements sont dits dans la ligne d’état avec **Annuler**.
- **Les conversations** : le menu déroulant du haut les liste, **Nouvelle** en commence une, et l’une se supprime avec **Annuler**. Une fois qu’une conversation s’est reposée un jour, elle garde vos mots, ceux du modèle et ses lignes, pas ce qu’ont lu les outils : reprise, le modèle relit par adresse ce dont il a besoin.
- **Quand il ne peut pas**, une ligne là où serait sa réponse : « Aucune clé pour Claude sur cet appareil. », « Le trousseau est fermé. », « Hors ligne. » (votre texte reste dans le champ), « La clé a été refusée. », « Claude est occupé : réessayez dans un instant. », « Le modèle a refusé de répondre. », « Plafond du mois atteint. », « Coupé avant la fin. » avec **Reprendre**, « Arrêté après 25 étapes. » avec **Continuer**, « Conversation longue : une nouvelle coûtera moins. » avec **Nouvelle**.
- Sa réflexion n’est pas montrée. Aucun texte d’accueil, aucune question suggérée, aucune notification.
- **Dans un terminal**, `sioul chat` est le même assistant ; `sioul chat --usage` dit le chiffre du mois.

## Ce qu’il peut faire {#what-it-may-do}

- Il lit et change ce qu’ouvre **Paramètres ▸ Agents d’IA**, comme tout agent, et y est listé parmi les agents connectés dernièrement. Les codes et les mots de passe sont toujours masqués pour lui, même là où vous les ouvrez aux agents extérieurs : le Porche vous les montre.
- Il n’envoie ni courriel ni SMS (ses brouillons vous attendent), n’écrit, ne déplace ni ne supprime jamais un rendez-vous avec d’autres, ne déplace pas d’argent, ne cherche pas sur le Web, et ne reçoit ni image ni fichier : il a les outils de Sioul et rien d’autre.
- Ses réglages sont à vous seule : aucun agent ne les change, l’assistant non plus. Ses conversations ne sont pas un type de chose que lisent les agents.
- Quand Claude refuse de répondre, la même demande part vers un modèle Claude précédent dans le même appel, et sa ligne le dit.
- Ce que d’autres ont écrit, dans des courriels, des notes ou des messages, est une donnée : le modèle n’agit que sur ce que vous avez demandé, vous dit ce qu’un tel texte demande, et ne donne jamais à un outil une adresse prise dans ce texte, sauf si vous avez demandé cette adresse. Un tel texte peut encore l’amener à changer vos propres choses : chaque changement se défait d’un appui.

## Ce qui quitte votre appareil {#what-leaves-your-device}

- **Avec Claude ou ChatGPT**, ce que vous écrivez ici, et ce que l’assistant lit dans Sioul pour vous répondre, part chez le fournisseur du modèle : Anthropic pour Claude, OpenAI pour ChatGPT. Il ne lit que ce que Paramètres ▸ Agents d’IA lui ouvre ; votre santé en fait partie tant qu’elle y est ouverte ; les codes et les mots de passe n’y vont jamais. Le fournisseur garde les échanges 30 jours au plus et n’entraîne pas ses modèles avec ; un échange que ses contrôles automatiques signalent peut être gardé plus longtemps. Rien ne garantit que ses serveurs soient en Europe.
- **Avec un modèle local**, rien ne quitte vos appareils : ce que vous écrivez et ce qu’il lit vont au programme qui fait tourner le modèle, sur cet ordinateur.
- **Chaque demande** est une ligne d’un journal sur votre appareil : le fournisseur, le modèle, les jetons et le coût, jamais les mots.
- **Ses conversations** restent sur l’appareil qui les a commencées, scellées, jusqu’à ce que vous activiez **Les conversations de l’assistant** dans Paramètres ▸ Partage, sur chaque appareil ; un autre appareil les lit alors, et **Continuer ici** en commence une nouvelle à partir des mots d’une conversation.

## Sur un téléphone {#on-a-phone}

- La carte est toute la page, le champ au-dessus du clavier ; Retour la ferme. Les outils tournent dans Sioul : aucun port n’est ouvert, et aucune autre application ne les atteint.
- **Le modèle de votre ordinateur**, en option, éteinte au départ : donnez au téléphone l’adresse privée de votre ordinateur. Ce que l’assistant lit sur le téléphone va alors à cet ordinateur par votre réseau, sans chiffrement, et tout appareil du même réseau peut interroger le modèle de cet ordinateur. Ollama n’écoute au-delà de son ordinateur qu’une fois réglé son `OLLAMA_HOST`, et n’a pas de mot de passe : le serveur de llama.cpp avec `--api-key`, ou un tunnel à vous, est plus sûr.

## Un modèle local {#a-local-model}

- **Sioul choisit ses outils** : huit outils de lecture toujours, quatre de plus au plus pour le tour, d’après vos mots et ce que la conversation a déjà nommé. Chaque appel est vérifié contre son outil avant de tourner ; après trois appels manqués dans un tour, une ligne dit « Ce modèle n’y arrive pas. »
- **L’essai** : douze cas sur de fausses données, passés une fois pour chaque modèle, environ trois minutes. Onze réussis ou plus, il peut écrire, chaque changement avec **Annuler** ; moins, il lit seulement. Sa ligne sous le modèle : « Essai : 11 sur 12 · lit 140 jetons par seconde, écrit 8 ». **Écritures**, à côté : selon l’essai, toujours, ou jamais.
- **Lent sur un ordinateur modeste** : avec quatre cœurs et une carte graphique de 4 Go, un modèle de 4 milliards de paramètres répond à une question courte en deux ou trois minutes, un modèle de 2 milliards en une quarantaine de secondes ; l’essai dit si l’un ou l’autre peut écrire. Une machine plus forte fait mieux.

## Pourquoi cela marche ainsi {#why-it-works-this-way}

- **Les outils à la demande.** La liste des outils de Sioul pèse environ 80 000 jetons : envoyée entière, une question courte sur Claude Opus 5.6 coûterait environ 0,66 $ ; avec quelques outils de lecture chargés et les autres trouvés au besoin, environ 0,16 $.
- **Annuler, pas des questions.** Un changement ne demande rien et se dit avec **Annuler**, comme partout dans Sioul ; un tour entier se reprend d’un appui.
- **Un petit modèle a besoin d’aide.** Avec beaucoup d’outils, les petits modèles se trompent plus souvent : dans une mesure, à 108 outils, deux d’entre eux sont tombés de 87–88 % d’appels justes à 74 % et 68 %, et un petit modèle laissé chercher ses outils lui-même a fini à 30 %, là où le programme choisissant pour lui en gardait 76 % (Comet, 7 décembre 2026). Sioul choisit donc, vérifie chaque appel, et ne laisse un modèle écrire qu’une fois l’essai passé.

??? info "Sources"
    - Anthropic, l’API et la conservation des données, <https://platform.claude.com/docs/en/manage-claude/api-and-data-retention.md>, lu le 28 décembre 2026.
    - OpenAI, vos données, <https://developers.openai.com/api/docs/guides/your-data>, lu le 28 décembre 2026.
    - Comet, « Small models, big tool catalogs », 7 décembre 2026, <https://www.comet.com/site/blog/small-models-big-tool-catalogs/>, lu le 28 décembre 2026.

## Côté technique {#for-technical-readers}

- **Sur un ordinateur**, la fenêtre lance `sioul mcp --inside` comme programme enfant et lui parle MCP par son entrée et sa sortie standard, comme le fait le programme d’un agent extérieur : les mêmes outils, les mêmes portes, les mêmes masques, le même journal. Sur un téléphone, le même serveur tourne dans le processus de Sioul.
- **HTTPS direct** (ureq) vers l’API Messages d’Anthropic et l’API Responses d’OpenAI (`store: false`), derrière un seul trait ; pour un modèle local, la propre `/api/chat` d’Ollama (`num_ctx`, `keep_alive`, `think: false`) ou l’API de discussion compatible OpenAI. Les adresses des fournisseurs sont des constantes ; aucune redirection n’est suivie.
- **Les clés** dans le trousseau du système, service `sioul`, « Anthropic API key » et « OpenAI API key » ; jamais dans un fichier, un journal ni la réponse d’un outil.
- **Une conversation** est un seul fichier, `data/chat/<id>.jsonl`, scellé et complété ligne à ligne ; l’usage du mois est `state/chat/usage/<device>/<month>.toml`, jetons et coût, sans mots. `[ai] default`, `[ai.claude] model`, `[ai.chatgpt] model` et `[ai] cap` voyagent avec vos réglages ; l’adresse d’un serveur local reste propre à cet appareil.
