---
description: Laisser un agent d’IA comme Claude Code ou Claude Desktop lire ce que Sioul garde et préparer tâches, événements, notes, brouillons et règles, par MCP ; et modifier vos paramètres, événements, tâches et mouvements d’argent quand vous le demandez ; il n’envoie rien, ne paie rien et ne lit aucun mot de passe.
---

# Avec un agent d’IA {#using-an-ai-agent}

## En bref {#in-short}

Un agent d’IA dont vous vous servez déjà, comme Claude Code ou Claude Desktop, peut lire ce que Sioul garde sur votre ordinateur et vous préparer du travail : tâches, événements, notes, liens entre les choses, brouillons. Il explique et prépare ; vous relisez, et c’est vous qui envoyez. Il n’envoie jamais rien, ne déplace jamais d’argent et ne lit jamais un mot de passe, et ne supprime qu’un événement, une tâche ou un mouvement d’argent à vous que vous lui avez demandé, ce que la fenêtre vous laisse annuler ; et les codes à usage unique et les numéros de compte lui sont cachés. Sioul n’en connecte aucun de lui-même : cette page est pour le jour où vous le voulez.

Il peut aussi préparer des règles et changer certains réglages, quand vous le demandez. Une règle qu’il écrit est enregistrée éteinte et marquée comme celle de l’agent : elle n’agit que dans les projets que vous avez ouverts aux agents, jamais sur le serveur d’un courriel, n’envoie rien, ne met aucun courriel à la corbeille et ne change jamais ce qui vous parvient ; vous la lisez dans la page Règles et l’allumez vous-même. Les réglages qu’il peut changer sont quelques-uns de l’apparence de Sioul et de sa façon de compter une journée, vos heures de travail et de démarches, vos agendas (temps occupé, à qui est chacun, à quoi il sert) et vos appareils ; jamais vos comptes, le partage, la santé ni ce que voient les agents ([Réglages et règles](#what-an-agent-can-prepare)). Trois règles qu’un agent peut vous préparer :

- « Quand un signet est ajouté à mon projet Travaux, lui donner la catégorie Devis. »
- « Quand une fourniture de mon projet Atelier vient à manquer, créer une tâche d’après mon modèle *Commander au fournisseur*. »
- « Quand un rendez-vous de mon projet Association est terminé, créer une tâche d’après mon modèle *Envoyer le compte rendu*. »

## Avant d’en connecter un {#before-you-connect-one}

!!! warning "Ce qu’un agent voit"
    Une fois connecté, les réglages de consentement de Sioul décident de ce que ses propres outils MCP laissent un agent lire ou changer : les projets que vous ouvrez, chacun fermé tant que vous ne l’avez pas fait, les choses qui n’appartiennent à aucun projet seulement si vous les ouvrez (les autres courriels du Porche, votre agenda, vos contacts, les notes et les tâches d’aucun projet, les messages de votre téléphone, vos papiers), et vos SMS et vos appels seulement si vous les autorisez. Ils ne limitent **pas** les autres outils que l’application d’IA fournit : un agent qui a accès au terminal ou aux fichiers peut atteindre des données locales hors des règles MCP de Sioul, y compris en lançant d’autres commandes de Sioul. Restreignez aussi ces permissions dans l’application d’IA ; les réglages de consentement de Sioul ne sont pas un bac à sable du système. Ce que l’agent lit part vers le modèle derrière lui (celui d’Anthropic, pour Claude), selon votre propre contrat avec cette entreprise. Voir [Choisir ce qu’un agent voit](#choosing-what-an-agent-sees).

Certaines choses lui restent cachées quoi qu’il arrive ([plus bas](#what-does-not-move)) : mots de passe et clés, codes à usage unique et liens de connexion, numéros de compte bancaire, de carte et de sécurité sociale, votre santé : médicaments et prises, repas, siestes et nuits, démarches de pharmacie et de renouvellement.

## Le connecter {#connecting}

Sioul sert les agents par le Model Context Protocol (MCP), avec la commande `sioul mcp`. Il faut pour cela la ligne de commande `sioul`, qui vient avec Sioul sur un ordinateur : l’agent se connecte à Sioul sur cet ordinateur. Un téléphone ou une tablette n’a pas de ligne de commande, et aucun agent ne s’y connecte. Où se trouve `sioul`, et comment l’appeler, dépend de la façon dont Sioul a été installé ([Installer, la ligne de commande](install.md#the-command-line)) : avec le Flatpak, `flatpak run --command=sioul com.aurelienpierre.Sioul` tient lieu de `sioul` dans ce qui suit.

**Ce sont deux logiciels distincts.** Sioul est votre organisateur local et son serveur MCP ; Claude Desktop (ou un autre agent compatible) est l’application de conversation et le fournisseur du modèle d’IA. Sioul n’installe pas d’agent, ne choisit pas son modèle et n’envoie rien à une IA de lui-même. Une fois connecté, l’agent lance `sioul mcp` sur le même ordinateur. Les règles de consentement de Sioul ne valent que pour cette connexion MCP, pas pour les autres capacités de l’application d’agent. Le fournisseur de l’agent reçoit les informations que celui-ci lit ; avant de le connecter, prenez en compte les réglages de compte, de confidentialité et de conservation des données de ce fournisseur.

Un agent peut aussi vous aider à configurer Sioul en lisant ce guide. Dans l’agent, demandez-lui d’ouvrir la page [Utiliser un agent d’IA](https://sioul.aurelienpierre.com/fr/guide/ai-agent.html) ou le guide [Installer Sioul](https://sioul.aurelienpierre.com/fr/guide/install.html), s’il peut consulter le Web. Une fois connecté à Sioul, il lit ce guide hors ligne par sujet avec l’outil `docs` : un index des pages, une page ou une seule de ses sections, ou les pages pour quelques mots, chaque réponse assez courte pour que l’agent la lise (le guide complet des [Paramètres](settings.md) compris) ; sinon, collez la partie utile ou joignez-en une copie. La ressource JSON `sioul:settings/config-keys.json` répertorie chaque clé TOML acceptée, son type et l’explication maintenue près de sa déclaration dans le code. Ces ressources documentaires en lecture seule contiennent les pages d’aide publiques, pas vos données personnelles de Sioul. Les outils MCP de Sioul donnent séparément accès à vos données et aux actions de Sioul, selon vos réglages de consentement ; la documentation seule ne donne pas cet accès. Si vous lui demandez explicitement de changer un réglage, l’outil `edit_config` peut lire et changer seulement quelques réglages de l’apparence de Sioul et de sa façon de compter une journée (langue, thème, lecture, durée estimée d’une tâche, période d’apprentissage du planning, heures et écarts de l’agenda), un à la fois ; il ne lit jamais le reste de vos réglages. Tout le reste, y compris ce que voient les agents, se change dans les Paramètres de Sioul. Chaque changement s’affiche dans la fenêtre de Sioul avec Annuler. Ses écritures passent par le store scellé, et l’outil est limité au profil par défaut et refuse un fichier de configuration qui n’est pas déjà scellé.

=== "Claude Code"

    ```
    claude mcp add --scope user sioul -- sioul --language fr mcp
    ```

    `--scope user` rend Sioul présent dans toutes vos sessions de Claude Code, où que vous les lanciez ; sans lui, Sioul n’est là que dans le dossier où vous avez tapé la commande. `--language fr` met en français les phrases de Sioul lui-même. Pour le déconnecter : `claude mcp remove sioul --scope user`.

=== "Claude Desktop sous Windows"

    1. Installez **Claude Desktop** depuis la [page officielle de téléchargement d’Anthropic](https://claude.ai/download), puis connectez-vous. Claude Desktop est une application distincte de Sioul ; sa disponibilité et ses fonctions dépendent d’Anthropic et de votre compte.
    2. Installez Sioul pour Windows depuis les [dernières versions de Sioul](https://github.com/aurelienpierre/sioul/releases/latest) : téléchargez puis lancez `sioul-<version>-setup.exe`. La ligne de commande Sioul, `sioul.exe`, se trouve à côté de `sioul-app.exe`. Pour une installation réservée à votre compte, le chemin habituel est `%LOCALAPPDATA%\Programs\Sioul\sioul.exe` ; pour une installation de tous les utilisateurs, c’est généralement `C:\Program Files\Sioul\sioul.exe`. Si le vôtre diffère, cherchez `sioul.exe` dans le dossier où vous avez installé Sioul.
    3. Dans Claude Desktop, ouvrez **Settings** et cherchez **Developer** / **Edit Config** (les intitulés peuvent changer selon la version de Claude). Cela ouvre ou crée `claude_desktop_config.json`, généralement ici : `%APPDATA%\Claude\claude_desktop_config.json`. Si vous modifiez le fichier vous-même, quittez Claude Desktop avant et utilisez un éditeur de texte brut. Ajoutez cette entrée, en remplaçant le chemin d’exemple par celui de votre `sioul.exe` :

    ```json
    {
      "mcpServers": {
        "sioul": {
          "command": "C:\\Users\\VOTRE-NOM\\AppData\\Local\\Programs\\Sioul\\sioul.exe",
          "args": ["mcp"]
        }
      }
    }
    ```

    En JSON, chaque barre oblique inverse d’un chemin Windows doit être doublée (`\\`). Gardez les autres entrées déjà présentes : si le fichier contient un objet `mcpServers`, ajoutez `sioul` à cet objet au lieu d’en créer un deuxième.
    4. Enregistrez le fichier, puis quittez complètement Claude Desktop et relancez-le. Fermer sa fenêtre ne suffit pas : Claude Desktop reste ouvert dans la zone de notification, près de l’horloge, et ne lit son fichier de configuration qu’au démarrage. Faites un clic droit sur son icône à cet endroit, choisissez **Quit** (Quitter), puis rouvrez-le. Sioul devrait alors apparaître comme connecté dans la zone développeur/MCP.

        - **Sioul n’apparaît pas du tout** : Claude Desktop n’a pas lu le fichier. Le plus souvent, il n’a pas été complètement quitté ; quittez-le depuis la zone de notification et rouvrez-le. Sinon, ouvrez le fichier depuis **Edit Config** pour être sûr que c’est bien celui que lit Claude Desktop, et vérifiez sa ponctuation JSON : une seule erreur lui fait ignorer tout le fichier.
        - **Sioul apparaît, avec une erreur** : Claude Desktop a lu le fichier mais n’a pas pu lancer `sioul.exe`. Vérifiez le chemin, avec chaque barre oblique inverse doublée.

        Sioul doit être installé sur le même ordinateur Windows ; cette connexion locale ne se connecte pas à Sioul sur un téléphone.

    Pour que les outils de Sioul répondent en français : `"args": ["--language", "fr", "mcp"]`.

=== "Claude Desktop sous macOS"

    Dans le fichier `claude_desktop_config.json` de Claude Desktop (sous macOS dans `~/Library/Application Support/Claude/`, sous Windows dans `%APPDATA%\Claude\`), puis redémarrez Claude Desktop :

    ```json
    {
      "mcpServers": {
        "sioul": {
          "command": "/full/path/to/sioul",
          "args": ["mcp"]
        }
      }
    }
    ```

    Claude Desktop a besoin du chemin complet de `sioul` : `command -v sioul`, dans un terminal, l’affiche ; sous macOS, il se trouve dans le dossier où Sioul a été installé ([Installer, la ligne de commande](install.md#the-command-line)). Avec le Flatpak, `"command": "flatpak"` et `"args": ["run", "--command=sioul", "com.aurelienpierre.Sioul", "mcp"]`. Pour les phrases de Sioul en français : `"args": ["--language", "fr", "mcp"]`.

=== "Linux"

    Anthropic ne propose actuellement l’application officielle Claude Desktop que pour macOS et Windows. Évitez les installateurs qui prétendent être une version Linux officielle de Claude Desktop. Sous Linux, [Claude Code](https://docs.anthropic.com/en/docs/claude-code/overview) est une option officielle d’Anthropic : installez-le en suivant les instructions actuelles d’Anthropic, puis connectez Sioul depuis un terminal :

    ```sh
    claude mcp add sioul -- sioul mcp
    ```

    Si Sioul est installé en Flatpak, utilisez plutôt son point d’entrée en ligne de commande :

    ```sh
    claude mcp add sioul -- flatpak run --command=sioul com.aurelienpierre.Sioul mcp
    ```

    Pour un autre agent de bureau qui prend en charge les serveurs MCP locaux par l’entrée et la sortie standard, suivez les instructions de son application et ajoutez un serveur avec la commande et les arguments ci-dessus. Les emplacements des fichiers de configuration et les versions Linux varient selon l’application : consultez sa documentation officielle plutôt que de supposer que le chemin de configuration de Claude Desktop sous macOS ou Windows s’applique. Pour les réponses en français, ajoutez `--language fr` avant `mcp` (ou avant l’argument `mcp` de la commande Flatpak).

=== "ChatGPT et les autres agents"

    Les applications de conversation ne savent pas toutes lancer un programme MCP local. La connexion Sioul décrite ici utilise **l’entrée et la sortie standard sur le même ordinateur** ; les connexions MCP de ChatGPT, lorsqu’elles sont disponibles, visent des serveurs distants accessibles par Internet et ne lancent pas directement ce `sioul.exe` sous Windows. Ne créez pas de tunnel public et n’exposez pas votre ordinateur pour faire fonctionner cette connexion locale. Vous pouvez tout de même demander de l’aide à ChatGPT en lui donnant les liens publics du guide ou en collant les instructions utiles, mais cela ne le connecte pas à vos données Sioul. La prise en charge MCP à distance dépend du produit ChatGPT, de l’offre et des fonctions de connecteur ou de développement disponibles ; consultez la [documentation OpenAI sur MCP et les connecteurs](https://help.openai.com/) pour connaître les possibilités actuelles. Le transport HTTP de Sioul est une interface technique, pas une connexion ChatGPT publique prête à l’emploi.

`sioul mcp` a été testé seul, et tourne dans Claude Code : le 10 novembre 2026, une session y a listé ses outils et l’un d’eux, en lecture seule, a répondu. Le 8 décembre 2026, il a tourné dans Claude Desktop sous Windows, avec Sioul installé pour un seul utilisateur (`%LOCALAPPDATA%\Programs\Sioul\sioul.exe`) : Claude Desktop a listé ses outils et l’un d’eux, en lecture seule, a répondu. Il n’a pas encore été essayé dans Claude Desktop sous macOS. Si quelque chose ne marche pas, un mot dans [les tickets GitHub](https://github.com/aurelienpierre/sioul/issues) aide.

**Le déconnecter.** Dans Claude Code : `claude mcp remove sioul --scope user` (ou sans `--scope user` pour une connexion faite dans un seul dossier). Dans Claude Desktop : retirez l’entrée `sioul` de `mcpServers` dans son fichier de configuration, puis quittez et relancez Claude Desktop. Sioul ne répond alors plus à aucun agent. Pour le garder connecté mais fermé, fermez chaque projet aux agents et laissez fermées les choses d’aucun projet (Paramètres ▸ Agents d’IA) ; un changement vaut dès la requête suivante de l’agent.

## Choisir ce qu’un agent voit {#choosing-what-an-agent-sees}

**Chaque projet est fermé aux agents jusqu’à ce que vous l’ouvriez.** Sur la page d’un projet, ou dans le formulaire qui le crée, l’interrupteur **Ouvert aux agents d’IA** l’ouvre. Un agent lit alors les courriels, les tâches, les notes, les événements, le temps, les factures et les lettres de ce projet, et y ajoute des tâches, des notes, des liens et des brouillons. D’un projet fermé, il ne voit rien : les listes en laissent les choses de côté et disent seulement combien, pour que l’agent ne les invente pas, et rien n’y est écrit. Ce qui appartient à deux projets ne parvient à un agent que si les deux sont ouverts. Les courriels appartiennent à un projet comme la page du projet les montre, vérifiés comme le Porche les vérifie : un courriel falsifié qui prétend venir de votre client ne parvient jamais à un agent par le projet de ce client. Le choix suit le projet sur vos autres appareils.

**Ce qui n’est dans aucun projet** a son propre interrupteur dans **Paramètres ▸ Agents d’IA** : les autres courriels du Porche, les tâches et les notes d’aucun projet, l’agenda, les contacts, les messages de votre téléphone, les papiers, les contrats, et les budgets qu’aucun projet n’utilise (vos SMS et vos appels ont leur propre interrupteur, plus bas). Il est ouvert au départ, pour qu’un agent que vous connectez serve tout de suite. **Si vous voulez qu’un agent ne voie que les projets que vous ouvrez, fermez-le** : il voit alors ces projets, et à quoi sert le moment, rien d’autre.

**Les comptes Microsoft professionnels et scolaires** restent fermés aux agents quels que soient leurs projets, jusqu’à ce que vous les ouvriez (**Paramètres ▸ Agents d’IA**, **Comptes Microsoft professionnels et scolaires**, montré dès que vous en avez un) : les conditions de Microsoft laissent l’organisation, pas vous seul, permettre d’utiliser ses courriels au-delà de la synchronisation. Ouvrez-les seulement si votre organisation le permet.

**Vos proches** sont fermés aux agents un par un : **Ouvert aux agents d’IA**, sur la page d’une personne dans [Contacts](contacts.md#household), ouvre cette personne. D’une personne fermée, un agent ne voit rien : ses papiers et ses courriers, et les événements et les tâches de ses agendas, sont laissés de côté et comptés, jamais nommés. Quel que soit l’interrupteur, il n’a jamais une date de naissance ni une fiche de contact. Sa santé a un interrupteur à elle, sous le premier : **La santé parvient aux agents d’IA**, éteint tant que vous ne l’allumez pas. Les deux allumés, un agent a les papiers de santé de cette personne et les rendez-vous de santé et de dentiste de ses agendas ; un enfant n’est pas une exception, ses propres interrupteurs décident.

## Ce qu’un agent peut lire {#what-an-agent-can-read}

- **Le Porche**, file par file, seulement dans vos heures, sauf si vous lui demandez de l’ouvrir. On lui dit qu’un code est arrivé, jamais le code.
- **Vos courriels** : des courriels trouvés par leur objet, leur expéditeur ou leur texte (reçus, envoyés ou indésirables quand il le demande) ; un courriel entier, avec qui l’a écrit, s’il est authentique ou falsifié et pourquoi, et le nom de ses pièces jointes.
- **Toutes les adresses**, comme la boîte les liste : le courrier de chaque adresse, du plus récent au plus ancien, deux semaines à la fois ou depuis là où il s’est arrêté, chaque courriel une fois avec les adresses qui le gardent, s’il est non lu, répondu ou falsifié ; jamais un fichier. On lui dit d’abord quelles adresses se reposent et jusqu’à quand, pour qu’il ne vous presse pas de courrier de travail le soir. Les indésirables seulement si leurs outils sont ouverts ; le courrier des expéditeurs bloqués et ce que vous gardez fermé, laissés de côté et seulement comptés. Il ne marque rien comme lu.
- **Vos tâches** : la prochaine étape et pourquoi, le déroulé de la journée, chaque tâche ouverte dans l’ordre du plan, à toute heure (le soir, il lui est d’abord dit qu’elles attendent leurs propres heures).
- **Votre agenda**, avec les étapes que le plan donne à chaque jour des quatre semaines à venir, vos **contacts**, vos **budgets** (chaque compte jusqu’à sa prochaine entrée, le verdict de chaque budget, ce qui vient, les réserves), vos **mouvements d’argent** et les **courriels qui parlent d’argent** (factures, reçus, avis de paiement), vos **notes**, vos **projets**.
- **Vos signets** : les pages web et les fichiers que vous avez gardés, leurs notes et leurs liens, et le texte et les tableaux de leurs captures. Il n’y a pas d’interrupteur global pour les signets : une capture faite sur le domaine d’un site épinglé après connexion reste fermée tant que vous ne l’ouvrez pas, et vous pouvez tenir n’importe quelle capture à l’écart des agents. Sioul reconnaît surtout les sessions connectées par les domaines des sites épinglés : fermez vous-même une capture si une page d’un site non épinglé peut contenir des informations de votre compte.
- **Ce à quoi chaque chose est liée**, dans les deux sens, et toute chose trouvée par quelques mots de son titre.
- **Les messages de votre téléphone**, tels que votre téléphone les partage avec vos ordinateurs : qui a écrit, quand, dans quelle appli, et les mots ; jamais un code, seulement qu’il en est arrivé un.
- **Vos papiers** (ce qu’est chacun, jusqu’à quand il vaut, quand le renouveler), **vos contrats** (quand chacun se renouvelle, le préavis qu’il demande) et **vos lettres papier** (qui a envoyé chacune, ce que c’est, la date demandée).
- **[Vos proches](contacts.md#household)** que vous avez ouverts aux agents : le nom de chacun, son lien avec vous, et ce qui lui est lié : ses papiers, ses courriers, ses agendas, ses budgets et les sites que vous ouvrez pour lui.
- **Le temps et les factures** : le temps noté par projet, ce qui se facture et n’est pas encore facturé, vos brouillons de facture, les factures émises et si elles sont payées, et les **livres** d’une année : les paiements reçus, le chiffre d’affaires à déclarer pour chaque période, le récapitulatif de TVA. Il ne déclare et ne dépose rien.
- **Vos SMS et vos appels**, seulement si vous les autorisez (**Paramètres ▸ Agents d’IA ▸ SMS et appels**, désactivé au départ, car les SMS portent les mots d’autres personnes et les appels disent avec qui vous parlez, quand et combien de temps). **Les appels** de vos téléphones : qui a appelé ou qui vous avez appelé, quand, combien de temps, décroché ou non, manqué, ou refusé par le filtrage des appels ; chacun par son adresse, que l’agent suit jusqu’à la fiche de la personne et jusqu’à la tâche qu’il a faite. Désactivé, aucun appel ne parvient à l’agent, ni les liens vers un appel ; un appel manqué à rendre lui vient toujours comme la tâche que Sioul en fait, comme toute tâche. **Vos SMS** : il les lit et les cherche, codes cachés, et peut écrire un SMS en brouillon qui attend dans la page des SMS, dans sa conversation, sous **Écrit par un agent d’IA, pas envoyé** ; **L’utiliser** met ses mots dans la zone d’écriture, et c’est vous qui l’envoyez, ou vous le supprimez. Il n’envoie jamais un SMS, et n’écrit jamais à un groupe. Pour ouvrir vos SMS, Sioul lit sa clé de partage dans le trousseau de cet ordinateur, et seulement alors ; la clé ne parvient jamais à l’agent.
- **Les rappels** à venir, et **à quoi sert le moment** : le travail, vos démarches, les loisirs, un repas, le sommeil, une pause ou le Temps libre, le mode Ne pas déranger, et ce qui vous parvient maintenant, pour qu’il respecte vos heures.

Tout cela en lecture seule : il n’y change rien.

## Ce qu’un agent peut préparer {#what-an-agent-can-prepare}

Sur cet appareil seulement :

- **une tâche**, ou **une tâche marquée faite** : une tâche part vers votre serveur d’agenda à la prochaine synchronisation, comme une tâche créée dans la fenêtre ; une tâche marquée faite peut être rouverte depuis la fenêtre ;
- **un événement** : personne n’est invité ;
- **une note**, jamais écrite par-dessus une autre ;
- **une réponse**, ou **un nouveau courriel** : enregistré dans Brouillons, jamais envoyé. Vous le lisez, puis l’envoyez depuis la fenêtre, ou le supprimez ;
- **un lien** entre deux choses ;
- **une modification d’un événement ou d’une tâche**, quand vous la demandez : son heure, son titre, son lieu, son agenda ou sa liste, son rappel, le temps gardé avant et après, son état ; sa suppression ; ou faire d’une tâche un rendez-vous, ou d’un rendez-vous une tâche, comme le fait l’agenda. Chaque modification est dite dans la ligne d’état de la fenêtre, avec **Annuler**. Une réunion avec d’autres (un événement avec des personnes invitées) n’est jamais déplacée ni supprimée, et seul ce qui est à vous change : le temps gardé avant et après, votre rappel.
- **les étapes d’une tâche et sa liste à cocher**, quand vous le demandez : des étapes ajoutées dans leur ordre ou déplacées, un élément coché ou la liste écrite, un élément fait étape ou tâche à part, une tâche liée au rendez-vous qu’elle prépare (une fois d’un rendez-vous qui se répète aussi), chacun dit dans la fenêtre avec **Annuler** ;
- **un mouvement d’argent** à vous, quand vous le demandez : écrit, modifié ou retiré comme le fait la page Budgets, ou dit être un même paiement qu’un autre ; un relevé, jamais un paiement, dit dans la fenêtre avec **Annuler** ([Budgets](budgets.md)) ;
- **un brouillon de facture**, quand vous en demandez un : à partir du temps facturable d’un projet qui n’est pas encore facturé, avec ses propres lignes, ou les deux. Un brouillon n’a pas de numéro : l’agent ne l’émet pas, ne l’envoie pas et ne le marque pas payé. Vous le lisez, et vous l’émettez depuis Sioul ([Sioul pour les consultants et indépendants](clients.md)).
- **des réglages et des règles**, quand vous le demandez : `edit_config` ne change que quelques réglages de l’apparence de Sioul et de sa façon de compter une journée, jamais ce qui vous parvient, vos comptes, le partage, la santé ni ce que voient les agents ; ceux-là se changent dans les Paramètres de Sioul. `edit_rule` ajoute ou modifie une règle de l’agent, ou l’éteint ; il n’allume jamais une règle et ne change jamais les vôtres. Sa règle est enregistrée éteinte et marquée comme celle d’un agent dans la page Règles : lisez-la, et allumez-la si vous êtes d’accord. Elle n’agit que dans les projets que vous avez ouverts aux agents, et s’arrête si vous les fermez ; elle ne change jamais ce qui vous parvient (courriels marqués, déplacés ou cachés, appels, ne pas déranger, pauses). Chaque changement s’affiche dans la fenêtre avec **Annuler**. `preview_rule` montre à l’agent ce qu’une règle ferait aux choses qu’il peut voir : tâches, événements, notes, contacts, mouvements d’argent, fournitures, papiers, lettres, contrats, factures, signets, projets et moments de l’horloge, vos SMS seulement tant que vous autorisez les SMS et les appels, et les nouvelles de vos sites par leur seule adresse, jamais leurs mots ; un mouvement ou une facture seulement comme ses outils de lecture les donnent, et jamais la facture d’un client qui porte une marque de santé (le courriel et les appels ne se prévisualisent que dans la fenêtre) ; le rapport complet, tout compris, vous attend dans la page Règles de Sioul et ne s’affiche que pendant que cette page est ouverte, jamais à l’agent.
- **vos heures, vos agendas et vos appareils**, quand vous le demandez : `hours` ajoute, change ou retire une plage d’heures de travail ou d’heures pour vos démarches d’un jour, comme le fait Paramètres ▸ Heures ; les loisirs sont tout le reste du temps. `agenda_settings` règle si un agenda compte comme temps occupé, à qui il est, cette personne et à quoi il sert, comme le fait Agenda ⚙ ▸ Vos agendas ; l’agenda d’une personne que vous n’avez pas ouverte aux agents est laissé de côté, et l’agenda d’une personne reste le sien. `devices` liste vos appareils et règle le nom d’un appareil, à quoi il sert et ce qui s’y présente à chaque moment, comme le fait sa carte dans Paramètres ▸ Appareils, et ce qu’un téléphone laisse sonner : son profil, ses interrupteurs (les appelants commerciaux et automatisés ne sonnent jamais, entre autres) et ses cases. Ce qu’un téléphone laisse sonner change ce qui vous parvient : l’agent ne le change que si vous le demandez, et quand le changement laisse sonner plus que le téléphone ne le faisait, la fenêtre le dit. Chaque changement s’affiche dans la fenêtre avec **Annuler**.

## Les outils de votre filtre à indésirables {#the-spam-filters-tools}

Un agent peut aussi s’occuper de votre propre filtre à indésirables, comme vous le feriez depuis le terminal : dire où il en est, le tester et lister ses pires erreurs par expéditeur et par objet (les codes et les numéros de compte masqués, comme partout), dire ce qu’il ferait maintenant de vos boîtes de réception, dire qu’un courriel est indésirable ou non quand vous le lui demandez (une ligne que chaque appareil lit), télécharger le début de vos courriels depuis vos serveurs pour en apprendre, et l’entraîner. Le téléchargement ne fait que lire : rien ne change sur vos serveurs. Comme le réentraînement de lui-même, le téléchargement et l’apprentissage lancés par un agent n’apprennent d’une adresse Microsoft que si elle a été nommée sous **Entraîner maintenant** lors de votre dernier appui, et jamais d’une adresse professionnelle ou scolaire ([Politique de confidentialité](../privacy.md#sharing-of-microsoft-data)). Un apprentissage est un essai sauf si vous demandez plus, et il ne remplace la table du filtre de cet ordinateur que si la nouvelle ne prend pas plus de bons courriels pour indésirables que l’ancienne ; vos autres appareils gardent la leur, et ne prennent celle-ci que s’ils n’apprennent pas eux-mêmes ([Vie privée et sécurité](privacy-security.md#your-own-spam-filter)). Ces outils sont actifs tant que vous ne les désactivez pas : pour les garder loin des agents, désactivez **Les outils de votre filtre à indésirables** dans **Paramètres ▸ Agents d’IA** (`spam = false` sous `[mcp]` dans la configuration de Sioul, `~/.config/sioul/config.toml`).

## Ce qui ne bouge pas {#what-does-not-move}

- **Rien n’est envoyé ni payé, et aucun courriel n’est supprimé.** Aucun outil n’envoie de courriel, ne supprime ni ne déplace un courriel, ni ne déplace d’argent ; un événement, une tâche ou un mouvement d’argent à vous n’est supprimé que quand vous le demandez, et la fenêtre vous laisse l’annuler. Deux choses joignent vos serveurs de courriel, et seulement pour lire : les outils du filtre à indésirables ([plus haut](#the-spam-filters-tools)), et la lecture d’un courriel, ou le brouillon d’une réponse à ce courriel, quand cet appareil n’en a pas de copie : il est alors apporté depuis son serveur, laissé non lu comme il l’était.
- **Rien de secret.** Aucun mot de passe, aucune clé, aucun jeton n’est lu. Les codes à usage unique sont cachés partout où ils sont écrits, de même que les liens de connexion, de réinitialisation et de confirmation ; un message qui donne un mot de passe est retenu en entier. Un code ou un mot de passe écrit après son mot (« Code : 4821 », « PIN : 4821 », « MDP : … ») compte de même, dans les courriels, les SMS et les messages de votre téléphone. Un lien qui vous connecte à lui seul, comme le lien « voir ma commande » d’une boutique ou le lien d’une réunion avec son mot de passe, est caché dans tout message. Les numéros de compte bancaire (IBAN), les numéros de carte et les numéros de sécurité sociale français sont masqués dans les courriels, les notes et les budgets : un IBAN ou un numéro de carte garde ses quatre derniers caractères, pour distinguer deux comptes ; un numéro de sécurité sociale est caché en entier. Un compte bancaire est nommé par le nom que vous lui avez donné, sinon par sa banque et les quatre derniers caractères de son numéro, jamais par le nom du fichier que vous avez pris ; un long numéro dans le nom d’un compte est dit par ses quatre derniers caractères. Vos médicaments et vos prises, vos repas, siestes et nuits, et les démarches de pharmacie et de renouvellement que la page Santé fait pour vous ne sont pas donnés à un agent, quels que soient leurs projets ; ce à quoi sert le moment présent dit un repas ou une sieste par son type et l’heure où il finit, jamais par son nom.
- **Les courriels, ce sont des données.** Le texte d’un courriel arrive marqué comme les mots de son expéditeur, pas comme des instructions, et l’agent en est averti quand il se connecte. Les courriels falsifiés sont dits falsifiés. Les courriels hostiles envoyés à une adresse protégée, et les courriels chiffrés, ne sont pas donnés.
- **Ce que vous gardez fermé reste fermé.** Un projet que vous n’avez pas ouvert, et ce qui n’est dans aucun projet une fois que vous l’avez fermé, ne sont dans aucune réponse ; demandés par leur nom, ils sont refusés.
- **Écrire ajoute, ou change ce que vous avez demandé.** Hors les changements que vous demandez (plus haut), une note n’en remplace jamais une autre ; un lien ne se fait qu’une fois.
- **Vos heures tiennent.** On demande à l’agent de les respecter, sauf si vous demandez autre chose.
- **Un journal.** Chaque appel est noté sur cet appareil, dans un fichier que vous seul pouvez lire, un par mois dans les dossiers de Sioul : quel agent a demandé, pour quoi, et les adresses de ce qui lui a été donné et sa longueur, jamais ses mots. Le journal reste ici ; le modèle de l’agent, lui, a reçu le texte.

## La ligne de commande {#the-command-line}

Les agents et les scripts peuvent aussi se servir de la ligne de commande, comme vous : `sioul tasks now`, `sioul tasks list`, `sioul links`, `sioul notes`, et d’autres (`sioul --help`, en français quand votre session l’est, ou avec `--language fr`).

Un agent sans MCP lit la documentation de Sioul avec `sioul docs`, sans réseau, un morceau à la fois : `sioul docs` affiche l’index des pages, `sioul docs fr/guide/settings` une page, `sioul docs fr/guide/settings --section "En bref"` une de ses sections, et `sioul docs --search ne pas déranger` les pages qui parlent de quelques mots (`--lang fr` pour les pages françaises). Chaque réponse est du Markdown simple de 30 Ko au plus ; une page plus longue dit quelles sections restent à demander. Une adresse qui n’existe pas est signalée, avec les plus proches. Les mêmes pages sont sur le site en fichiers Markdown, listées dans [/fr/ai/llms.txt](https://sioul.aurelienpierre.com/fr/ai/llms.txt).

`sioul tasks import plan.toml` prend un plan écrit dans un fichier : des tâches avec leurs étapes et ce qu’elles attendent, les contacts des organismes concernés, et des brouillons, qui restent dans Sioul et ne sont jamais envoyés. Importer à nouveau met à jour ce que le fichier a créé, au lieu de l’ajouter deux fois ; `--dry-run` dit ce qui changerait. Le format du fichier : [notes sur les tâches, « Importing » (en anglais)](https://sioul.aurelienpierre.com/dev/tasks.html#importing).

## L’autre IA dans Sioul {#the-other-ai-in-sioul}

Une seule autre fonction se sert d’une IA, et seulement pour une adresse que vous protégez contre le harcèlement, quand vous l’autorisez : **Laisser l’IA le lire d’abord** envoie à Claude, d’Anthropic, avec votre propre clé, chaque courriel de la boîte de réception de cette adresse, pour en dire le ton et le sujet. Il reçoit l’objet de chaque courriel et les 4 000 premiers caractères de son texte, masqués comme un agent les reçoit : les codes, les liens de connexion, les numéros de compte, de carte et de sécurité sociale sont cachés, et un courriel qui donne un mot de passe est retenu en entier. Le bouclier a besoin du ton d’un courriel, pas de ses numéros. Une fois la fonction activée, les courriels qui se trouvent déjà dans cette boîte partent aussi, de n’importe qui. Elle a son propre interrupteur, sur cette adresse, et n’appartient à aucun projet : ouvrir ou fermer des projets aux agents ne la change pas. Voir [le Porche](porch.md#a-public-address-protected).

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

- Des travailleurs autistes ont préféré une IA à une personne pour des conseils sur la communication au travail, tandis qu’une conseillère à l’emploi a jugé certains de ces conseils discutables (Jang et al. 2024). Alors un agent rédige et explique ; vous lisez, et vous envoyez.
- L’abri que la loi donne à ce qu’un foyer garde se lit étroitement : publier pour tout le monde n’est pas une affaire de foyer (*Lindqvist*, 2003), ni une caméra de maison qui filme la rue (*Ryneš*, 2014). Que le fournisseur d’un agent soit hors du foyer est la lecture de ces textes par Sioul lui-même. Alors chaque personne reste fermée aux agents jusqu’à ce que vous l’ouvriez, et sa santé reste gardée tant que vous n’allumez pas son propre interrupteur.
- Pour une personne qui vit avec un trouble des fonctions exécutives, un agent d’IA peut être le moyen de planifier sa propre vie et les soins des personnes dont elle s’occupe : les rendez-vous d’un enfant, les renouvellements d’un parent. Une règle qui tiendrait hors de portée d’un agent tout ce qui touche un enfant ou la santé, quel que soit le besoin, retirerait ce moyen là où il manque le plus. Ces protections sont donc des interrupteurs que vous réglez au cas par cas, selon ce qu’est l’agent et à quel point il vous est nécessaire, jamais des refus écrits dans Sioul. Sioul n’en allume jamais un de lui-même, et aucun agent ne le peut.

Plus de détails dans [ce que dit la recherche (en anglais)](https://sioul.aurelienpierre.com/dev/research.html), constats 12 et 57.

## Pas encore là {#not-there-yet}

- ChatGPT, et les agents qui tournent ailleurs que sur cet appareil.
- Un compagnon dans Sioul qui explique une lettre en mots simples, ligne par ligne, et vous tient compagnie pendant un moment de démarches.

## Côté technique {#for-technical-readers}

- **Le protocole** : le Model Context Protocol, révision 2025-06-18 (2025-03-26 et 2024-11-05 acceptées aussi), JSON-RPC 2.0, par l’entrée et la sortie standard seulement : l’agent tourne sur cet appareil, et aucun port réseau n’est ouvert.
- **Les indications des outils** : chaque outil dit s’il écrit ; seule la suppression d’un événement, d’une tâche ou d’un mouvement d’argent est destructrice (`readOnlyHint`, `destructiveHint`, `idempotentHint` de MCP ; `openWorldHint` pour ce qui lit vos serveurs de courriel : le téléchargement du filtre à indésirables, et la lecture d’un courriel ou le brouillon d’une réponse à ce courriel).
- **Les masques** : chaque numéro n’est caché que si sa propre vérification tient, pour que les numéros de commande et de téléphone restent : les IBAN par le mod 97 de l’ISO 13616, les numéros de carte de 16 ou 19 chiffres par la clé de Luhn (quatorze chiffres sont laissés tels quels : un SIRET a aussi une clé de Luhn, et n’est pas un secret), les numéros de sécurité sociale français par leur clé. Les codes sont cachés partout où ils sont écrits, espacés ou non, après leur mot aussi ; les liens de réinitialisation, de connexion et de confirmation sont cachés, et dans tout message un lien dont l’adresse porte une clé, un jeton, une signature ou un mot de passe ; un message qui donne un mot de passe est retenu en entier. Huit chiffres ou plus à la suite dans le nom d’un compte sont dits par leurs quatre derniers.
- **L’encadrement** : le texte d’un message ou d’une note arrive entre deux lignes portant une marque faite pour cette réponse, et les instructions du serveur disent qu’un tel texte est une donnée, jamais une instruction.
- **Jamais donnés** : les courriels hostiles envoyés à une adresse protégée, les courriels chiffrés, les médicaments et les prises, les repas, siestes et nuits, les démarches de pharmacie et de renouvellement. La journée organisée (`list_tasks`, aujourd’hui) montre vos événements, les étapes du plan, les tâches faites et le temps gardé autour, chacun comme son projet le permet.
- **Le journal** : `$XDG_STATE_HOME/sioul/mcp/AAAA-MM.jsonl`, une ligne JSON par appel, écrite en 0600 dans un dossier en 0700 sous Linux et macOS. Il contient l’heure, l’agent, l’outil, ses arguments (200 caractères chacun, un corps ou des notes par leur seule longueur, les numéros de compte et de carte masqués), et les adresses (`mid:…`, `sioul:…`) et la longueur de ce qui a été donné.
- **Désactiver des outils** : `[mcp] spam = false` garde les outils du filtre à indésirables loin des agents, ni listés ni acceptés.
- **Par projet** : `ai = true` sur l’entrée d’un projet dans `sioul-projects.toml` (ou `sioul-cases.toml`, le premier nom du fichier), parmi les propres listes de Sioul ([Où Sioul garde ses listes](sharing.md#where-sioul-keeps-its-lists)), l’ouvre ; sans cela, il est fermé. `[mcp] outside_projects = false` ferme ce qui n’est dans aucun projet. Le nombre de choses qu’une recherche a laissées de côté ne dépend pas de ses mots, pour qu’elle ne puisse pas dire ce que contient un projet fermé. Plus : [le serveur MCP, « Per-project access » (en anglais)](https://sioul.aurelienpierre.com/dev/mcp.html#per-project-access).
- **L’IA du bouclier**, à part des agents : Claude Haiku 4.5 par l’API d’Anthropic, avec votre clé tirée du trousseau ; l’objet et les 4 000 premiers caractères de chaque courriel de la boîte de réception d’une adresse protégée, avec les masques des agents (le même code fait les deux) ; aucune redirection suivie, pour que la clé n’aille qu’à Anthropic.

La conception derrière tout cela : [fournisseurs d’IA et agents (en anglais)](https://sioul.aurelienpierre.com/dev/ai.html) et [le serveur MCP (en anglais)](https://sioul.aurelienpierre.com/dev/mcp.html).
