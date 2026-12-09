---
description: "Un plan de sécurité qu’on peut tenir. Pourquoi Sioul demande des verrous solides, pour que les courriers puissent revenir au courriel, en sécurité ; comment séparer entrer et revenir, en trois couches indépendantes (ce que vous savez, votre coffre avec des clés de sécurité, un kit de secours sur papier en deux endroits) ; où se place chaque partie de Sioul dans ce plan ; ce contre quoi le plan protège, le plus probable d’abord ; deux clés de sécurité qui se reflètent, pas à pas, avec une clé OpenPGP créée hors ligne et gardée sur papier ; que faire quand un code PIN est bloqué ; le disque, le téléphone et S/MIME ; que faire, dans l’ordre, quand une clé de sécurité est perdue, le mot de passe maître oublié ou tous les appareils perdus ; et les habitudes qui le font tenir."
---

# Un plan de sécurité qu’on peut tenir {#security-plan}

## En bref {#in-short}

Sioul chiffre les courriels, fonctionne avec des clés de sécurité et ouvre votre gestionnaire de mots de passe pour une seule raison : que les courriers des banques, des assurances et des administrations puissent revenir dans votre boîte, en sécurité, au lieu d’être dispersés sur un portail par organisme ([pourquoi](privacy-security.md#why-sioul-encrypts-mail)). Des verrous solides apportent leur propre peur : celle de s’enfermer dehors.

Cette page est un plan contre cette peur, fait pour une personne fatiguée. Vous apprenez un seul mot de passe. Tout le reste est écrit une fois, gardé en deux endroits, et laissé tranquille jusqu’au jour où vous en avez besoin. Le plan sépare **entrer**, ce que vous faites chaque jour, de **revenir**, ce que vous ne ferez peut-être jamais, pour que perdre une chose ne vous coûte jamais tout.

Deux sections vont plus loin, pour un soir où vous en avez l’énergie : [ce contre quoi le plan protège](#threat-model), le plus probable d’abord, et [deux clés de sécurité qui se reflètent](#mirrored-keys), pas à pas, avec quoi faire quand un code PIN est bloqué. Puis [votre disque et votre téléphone](#disk-and-phone), et [S/MIME](#s-mime), que Sioul n’a pas.

Deux limites d’abord. Deux clés de sécurité qui portent la même clé OpenPGP n’ont pas encore été essayées dans Sioul, et l’usage par Sioul d’une clé de sécurité tenue contre un téléphone Android (NFC) n’a été essayé qu’avec une carte de substitution, pas avec une vraie clé ([Pas encore fait](#not-built-yet)). Essayez vous-même chaque étape de cette page avant de vous y fier.

## Pourquoi des verrous solides {#why-strong-locks}

Le courriel n’a pas été conçu pour être privé, et les organismes ont répondu en construisant chacun leur « messagerie sécurisée » : chacune avec son identifiant et son code, chacune un dépôt des données de millions de personnes, et plusieurs ont été piratées depuis 2020 ([le relevé, chaque fuite avec son communiqué](privacy-security.md#why-sioul-encrypts-mail)). Un courrier chiffré pour une clé que vous détenez peut dormir sur n’importe quel serveur sans être lisible, et alors il peut revenir dans votre propre boîte. Pour cela, vos clés et vos identifiants ont besoin de verrous assez solides pour s’y fier, et d’un chemin de retour qui ne dépende pas de la chance.

## Ce contre quoi le plan protège {#threat-model}

Un plan répond aux menaces dans l’ordre où elles viennent. Les voici, la plus probable d’abord, avec ce qui tient et ce qui ne tient pas.

1. **Des programmes qui tournent en votre nom, sur votre ordinateur.** Chaque programme que vous lancez a vos droits et peut lire vos fichiers : les scripts d’installation d’un paquet, que npm lance quand il l’installe ; le script de construction d’une bibliothèque Rust, que Cargo compile et lance avant de la construire ; l’extension d’un éditeur ; un agent d’IA que vous laissez travailler dans vos dossiers. Aucun n’a besoin d’une faille pour lire une clé secrète gardée dans un fichier de votre dossier personnel, et celui qui attend peut noter sa phrase de passe la prochaine fois que vous la tapez. Un fichier de clé chiffré ne fait que retarder cela d’un usage. Une clé gardée dans une clé de sécurité change la donne : un programme peut lui demander une signature tant qu’elle est branchée et déverrouillée, jamais la copier.
2. **Un appareil perdu ou volé éteint.** Le chiffrement du disque tient : sans sa phrase de passe ou sa clé, le disque est illisible. Sur un téléphone, Android chiffre votre stockage avec des clés qui ne s’ouvrent pas sans votre verrouillage d’écran (code PIN, schéma ou mot de passe), et son matériel sécurisé limite la vitesse des essais, si bien que même un code PIN court résiste. Un téléphone dont le chargeur d’amorçage (bootloader) est déverrouillé, comme c’est souvent le cas avec un système autre que celui du fabricant, démarre un logiciel que le fabricant n’a pas signé : qui le tient peut changer son système. Ce que cela retire à la limite des essais dépend du téléphone ; un long code PIN est le côté qui n’en dépend pas (ce dernier point est une déduction, pas un fait documenté).
3. **Volé allumé, ou en veille.** Le disque est ouvert, et votre session peut n’être que verrouillée. Ce qu’une clé de sécurité fait alors est limité par son code PIN et, si vous le demandez, par un toucher à chaque usage : sans un doigt sur la clé, elle ne fait rien. Un délai court avant le verrouillage de l’écran ferme le reste.
4. **Des sauvegardes et des synchronisations qui emportent des clés.** Une clé secrète dans un fichier voyage partout où va son dossier : une synchronisation dans le cloud, la sauvegarde d’un téléphone, un instantané du disque, un ordinateur vendu. Des clés qui ne vivent que sur des clés de sécurité et sur papier ne voyagent nulle part.
5. **Un déverrouillage forcé.** Quelqu’un qui peut vous y contraindre, à une frontière ou ailleurs, peut vous demander votre code PIN. Aucun verrou n’y répond ; ce qui aide, c’est moins de choses sur l’appareil, et un appareil éteint, dont le disque est fermé.

### Téléphones, ordinateurs et clés de sécurité {#phones-computers-keys}

- **Un ordinateur** fait tourner chaque programme que vous lancez avec vos droits : sa menace principale, c’est du code que vous avez lancé vous-même (1, plus haut).
- **Un téléphone** cloisonne chaque application. Android donne à chacune son propre utilisateur et son propre processus, et par défaut les applications ne peuvent pas atteindre les données les unes des autres ; aucun script de construction, aucun paquet, aucun agent n’y tourne en votre nom. Un téléphone résiste donc à la menace principale de l’ordinateur. Ses points faibles sont ailleurs :
    - Une application OpenPGP sur un téléphone garde sa clé secrète dans son propre stockage, chiffrée avec sa phrase de passe, pas dans le matériel sécurisé du téléphone. La FAQ d’OpenKeychain dit qu’aucune application sans privilèges root ne peut l’atteindre : une attaque qui obtient root le peut.
    - De telles attaques sont faites pour les téléphones : des failles dans les messageries et les navigateurs qui ne demandent aucun clic, comme l’attaque « zéro clic » par iMessage que Project Zero, chez Google, a démontée en 2021.
    - Un téléphone reçoit ses correctifs de sécurité au rythme de son fabricant ou des mainteneurs de son système, et son chargeur d’amorçage est souvent déverrouillé ([plus haut](#threat-model)).
    - Un téléphone vous suit partout : il est donc perdu, volé ou saisi plus souvent qu’un ordinateur (une déduction, pas un chiffre mesuré).
- **Une clé de sécurité** garde la clé là où aucune de ces menaces ne l’atteint : ce qui tourne sur l’ordinateur ou sur le téléphone peut lui demander une opération, avec son code PIN et un toucher, jamais la copier.

La sortie, sur un téléphone : une clé de sécurité tenue contre lui (NFC) y signe et y déchiffre, si bien que le téléphone n’a besoin d’aucune clé secrète. Sioul le fait sur Android, la clé tenue contre le dos du téléphone ou branchée sur son port USB-C ([Clé de sécurité](accounts.md#security-key)) ; il a été essayé jusqu’ici avec une carte de substitution, pas encore avec une vraie clé ([Fonctionne avec](compatibility.md)). OpenKeychain fonctionne lui aussi avec des clés de sécurité, en NFC et en USB.

### L’état de l’art {#state-of-the-art}

- **Des clés qu’on ne peut pas exporter.** Les parties OpenPGP et PIV d’une clé de sécurité, la puce TPM d’un ordinateur et le Keystore d’Android dans son matériel sécurisé font leur travail à l’intérieur de la puce. La documentation d’Android le dit du Keystore : un programme qui prend le contrôle d’une application « might be able to use the app’s keys but can’t extract their key material » (pourrait utiliser ses clés, mais pas en extraire la matière) ; Microsoft dit la même chose d’une clé gardée dans une puce TPM. Un logiciel malveillant peut utiliser une telle clé tant qu’elle est là et déverrouillée, jamais l’emporter.
- **Un toucher à chaque usage.** Une YubiKey peut demander un toucher avant chaque signature ou chaque déchiffrement : même un programme qui connaît votre code PIN obtient une opération par toucher. Un toucher prouve que quelqu’un est là, pas ce qui est signé ou déchiffré : une clé de sécurité n’a pas d’écran pour le montrer. Il rend donc l’usage en votre absence plus difficile ; il ne rend pas digne de confiance un ordinateur compromis, puisqu’un programme qui y tourne peut donner à la clé autre chose que ce que vous vouliez, et votre toucher y répond tout de même.
- **La clé principale hors ligne, des sous-clés sur deux clés de sécurité, une sauvegarde sur papier.** La clé principale, qui ne fait que certifier, est gardée hors de tout appareil et ne sert qu’à créer, renouveler ou révoquer les sous-clés ; les sous-clés qui signent, déchiffrent et authentifient vivent sur les clés de sécurité ; une copie sur papier fait tout revenir. C’est ce que recommande le guide YubiKey de drduh, et ce que fait [deux clés de sécurité qui se reflètent](#mirrored-keys).

Sioul s’y range : il utilise directement les clés d’une clé de sécurité, et n’en garde que la partie publique ([Clé de sécurité](accounts.md#security-key)). Une clé créée dans Sioul reste sur l’appareil, sa phrase de passe dans le trousseau de votre système : bien gardée contre un appareil perdu éteint, moins contre un programme qui tourne en votre nom, puisqu’il travaille dans votre session ouverte.

## Entrer n’est pas revenir {#getting-in-is-not-getting-back}

Le piège habituel est un cercle. Vos clés de sécurité ouvrent votre gestionnaire de mots de passe, et le gestionnaire garde les codes PIN de vos clés. Le mot de passe de votre messagerie est dans le gestionnaire, et le gestionnaire envoie ses codes à votre messagerie. Chaque verrou est solide, et une clé perdue ou un mot de passe oublié ferme tout le cercle d’un coup.

Pour sortir du cercle, chaque compte important reçoit un chemin de retour qui ne demande aucun autre compte et aucune clé de sécurité : un code ou une phrase sur papier. Les verrous de chaque jour restent solides ; le chemin de retour les contourne, simplement.

## Trois couches {#three-layers}

**1. Ce que vous savez.** Un mot de passe, celui de votre gestionnaire de mots de passe, appris par cœur. Un second si vous partagez entre vos appareils : la phrase de passe du partage de Sioul. Rien d’autre n’a besoin de vivre dans votre mémoire.

**2. Votre coffre et vos clés de sécurité.** Le gestionnaire de mots de passe garde tous les autres mots de passe, et les codes PIN de vos clés de sécurité. Deux clés de sécurité, enregistrées sur chaque compte qui les accepte, sont votre seconde étape de chaque jour : une clé de sécurité ne répond qu’au site pour lequel elle a été enregistrée, si bien qu’une fausse page ne peut pas la tromper. L’une reste sur votre trousseau de clés, l’autre à la maison.

**3. Un kit de secours, sur papier.** Les codes et les phrases qui font revenir chaque compte sans les deux autres couches. Il est imprimé ou écrit à la main, gardé en deux exemplaires en deux endroits (l’un hors de chez vous, ou dans une boîte qui résiste au feu), et il s’ouvre sans aucun compte, aucun appareil et aucune clé. Une copie sur une clé USB convient aussi, si elle est chiffrée avec un mot de passe que votre gestionnaire ne garde pas.

Ce que contient le kit :

| Pour | Ce qu’on y écrit |
|---|---|
| Votre gestionnaire de mots de passe | l’adresse de son compte et son serveur ; son code de récupération de la connexion en deux étapes |
| Votre messagerie | son adresse ; les codes de secours de sa connexion en deux étapes ; sa phrase de récupération ou son fichier de récupération, si votre fournisseur en propose |
| Vos deux clés de sécurité | le nom écrit sur chacune ; leurs codes, les mêmes sur les deux ([pourquoi](#same-pins)) : code PIN FIDO2 ; code PIN OpenPGP, code PIN administrateur et code de réinitialisation ; le mot de passe OATH, si vous en avez mis un ; le code PIN et le PUK de PIV, si vous utilisez PIV ; la liste des comptes où les deux sont enregistrées |
| Sioul, sur chaque ordinateur | le code de récupération de ce que Sioul y garde ([plus bas](#the-sealed-store-on-a-computer)) |
| Le partage de Sioul | sa phrase de passe |
| Vos courriels chiffrés | la sauvegarde sur papier de votre clé OpenPGP et la phrase de passe qui l’ouvre ([comment](#one-openpgp-key)) ; la clé publique, `public.asc`, sur une clé USB (le papier ne refait pas la clé sans elle) ; le certificat de révocation de la clé, imprimé |
| Le disque de votre ordinateur | sa phrase de passe, si ce n’est pas celle que vous apprenez ; sa clé de récupération ; une sauvegarde de son en-tête, sur la clé USB ([comment](#disk-and-phone)) |
| Votre téléphone | son code PIN ou son mot de passe d’écran, dès qu’il est assez long pour s’oublier |
| Votre mot de passe maître | à vous de choisir : voir [Les habitudes](#habits) |

**Le kit est lui-même un secret capital.** Qui tient son papier OpenPGP et la phrase de passe écrite à côté peut refaire votre clé : lire vos courriels chiffrés et signer à votre place. Qui tient le certificat de révocation peut révoquer votre clé. Ses codes ouvrent vos comptes. Protégez-le donc des personnes, pas seulement du feu : dans un endroit fermé, jamais dans le même sac ou le même tiroir que l’une ou l’autre clé de sécurité, jamais photographié ni numérisé dans un cloud.

## Où se placent les parties de Sioul {#where-sioul-s-parts-sit}

### Le coffre scellé d’un ordinateur {#the-sealed-store-on-a-computer}

Sur un ordinateur, ce que Sioul garde est scellé sur le disque avec une clé que garde le trousseau de votre système, et votre session l’ouvre ([Vos données restent à vous](privacy-security.md#what-stays-on-your-computer)). Le trousseau appartient à la couche 1 : le mot de passe de votre session l’ouvre. Si le trousseau perd un jour cette clé (un système réinstallé, un trousseau remis à zéro), un **moyen de retour** ouvre de nouveau ce que Sioul garde. **Paramètres ▸ Scellement** vous permet d’en garder trois, chacun facultatif, et de les changer ou de les retirer ensuite :

- **Une phrase de passe**, d’au moins 12 caractères, celle de votre partage si vous voulez. Elle reste la phrase de passe du jour où vous l’avez gardée, même si celle du partage change ensuite.
- **Un code de récupération**, 52 lettres et chiffres en groupes de quatre, montré une seule fois. Il va dans le kit. Un nouveau code remplace le précédent : écrivez le nouveau dans le kit, et barrez l’ancien.
- **Votre clé de sécurité**, avec son code PIN : chaque clé de sécurité que Sioul connaît sur cet ordinateur et qui sait déchiffrer. Une clé réinitialisée, ou qui a reçu une nouvelle clé de chiffrement, ne l’ouvre plus, et la page le dit.

Qui détient le disque de l’ordinateur et l’un de ces moyens de retour peut ouvrir ce que Sioul y garde : c’est pourquoi le kit reste loin de l’ordinateur.

Sans aucun moyen de retour, Sioul peut encore **Repartir de vos serveurs et de vos autres appareils** : vos courriels, vos agendas et vos contacts reviennent de leurs serveurs, et ce que votre partage transporte revient de vos autres appareils. Ce qui était scellé est mis de côté entier, jamais effacé, pour qu’un moyen de retour retrouvé plus tard l’ouvre encore.

Sur les téléphones et les tablettes, Sioul ne scelle ses fichiers que si vous le choisissez ([Sur un téléphone](privacy-security.md#on-a-phone)). Un moyen de retour peut être gardé dans Paramètres ▸ Scellement d’un téléphone scellé, mais un téléphone ne le demande pas encore à son démarrage : si Android perdait un jour la clé (les données de l’application déplacées sur un autre téléphone, qui n’emporte jamais les clés d’Android), ce qui y était scellé resterait fermé. Paramètres ▸ Scellement le dit alors et propose **Repartir de vos serveurs et de vos autres appareils** : ce qui était scellé est mis de côté, jamais effacé, Sioul s’ouvre de nouveau à vide, et vos courriels, agendas, contacts et ce que porte votre partage reviennent une fois que le téléphone rejoint de nouveau votre partage avec sa phrase de passe.

### La phrase de passe du partage {#the-sharing-s-passphrase}

Ce qui voyage entre vos appareils est scellé avec une clé tirée de la phrase de passe de votre partage ([Partager entre vos appareils](sharing.md#what-it-protects-and-what-it-cannot-hide)). Elle n’est gardée nulle part ni envoyée nulle part : personne ne peut la retrouver pour vous. Perdue, elle coûte un nouveau dossier de partage, jamais vos données : chaque appareil garde sa propre copie. Elle a sa place dans le kit parce que, le jour où tous vos appareils ont disparu, c’est elle qui permet à un nouveau de rejoindre le dossier des autres.

Le dossier de partage fait passer les changements entre vos appareils ; à lui seul, ce n’est pas une sauvegarde ([Entre vos appareils](without-sioul.md#between-your-devices)). Gardez au moins un appareil, ou une sauvegarde des dossiers de Sioul d’un ordinateur.

### Votre gestionnaire de mots de passe dans Sioul {#your-password-manager-in-sioul}

Sioul ouvre votre coffre Bitwarden lui-même, en lecture seule, et ne garde jamais votre mot de passe maître ([Votre gestionnaire de mots de passe](accounts.md#your-password-manager)). Sur un ordinateur, le coffre s’ouvre avec votre clé de sécurité comme seconde étape, ou avec la clé seule quand Bitwarden la connaît comme clé d’accès utilisée pour le chiffrement ; sur un téléphone, avec le mot de passe maître et un code. Chaque appareil garde les mots de passe de vos comptes dans son propre trousseau : un coffre verrouillé ou oublié n’empêche jamais vos courriels d’arriver sur un appareil déjà installé.

Une clé de sécurité sert à Bitwarden de deux façons différentes. **Enregistrée comme seconde étape** (connexion en deux étapes), elle est demandée après le mot de passe maître et ne le remplace jamais : elle ne déverrouille pas le coffre à elle seule. **Enregistrée comme clé d’accès avec le chiffrement activé**, elle ouvre le coffre sans le mot de passe maître. Il faut pour cela un navigateur et une clé de sécurité qui gèrent tous deux l’extension PRF de WebAuthn ; Bitwarden le documente dans son application web et dans son extension pour les navigateurs basés sur Chromium, jusqu’à cinq clés d’accès par compte, et pas pour les comptes soumis à l’authentification unique (SSO) d’une organisation, aux appareils de confiance ou à Key Connector. Une telle clé d’accès passe aussi outre la connexion en deux étapes. Essayez-la avant de vous y fier : verrouillez le coffre et ouvrez-le une fois avec chaque clé. Dans Sioul, le coffre ouvert par une vraie clé de sécurité n’a pas encore été essayé ([Pas encore fait](#not-built-yet)).

### Les clés de sécurité {#security-keys}

Une clé de sécurité FIDO2 sert à trois choses dans Sioul :

- **Les sites** : un site qui la demande la reçoit, son code PIN demandé dans la fenêtre de Sioul ([Les clés de sécurité](sites.md#security-keys)).
- **Votre coffre** : comme seconde étape de Bitwarden, ou comme clé d’accès (plus haut).
- **Les courriels chiffrés** : la partie OpenPGP de la clé signe et ouvre vos courriels, et ses clés privées ne la quittent jamais ([Clé de sécurité](accounts.md#security-key)).

FIDO2 et OpenPGP sont des parties distinctes de la clé, chacune avec son propre code PIN. Sioul ne fait qu’utiliser la clé : il ne demande jamais le code PIN administrateur, ne change ni ne débloque jamais un code PIN, et ne charge ni ne crée jamais de clés dessus.

### Les courriels chiffrés et leur clé {#encrypted-mail-and-its-key}

Une clé OpenPGP est la seule chose de ce plan qu’on ne peut pas refaire : les courriels chiffrés pour une clé perdue restent fermés. Sioul ne partage jamais vos propres clés secrètes entre vos appareils ([Chiffrement](accounts.md#encryption)). La clé qui compte se crée donc de préférence hors de la clé de sécurité, avec GnuPG, copiée une fois dans un endroit hors ligne, puis chargée sur vos clés de sécurité ou apportée dans Sioul avec **Importer une clé…**. Une clé créée sur la clé de sécurité elle-même ne peut pas être copiée, et une clé créée dans Sioul ne peut pas encore vous être remise en copie pour le kit (pas encore fait). Pour une clé créée dans Sioul, **Enregistrer le certificat de révocation** donne le papier qui dit, si elle est un jour perdue ou volée, qu’il ne faut plus l’utiliser. Pas à pas, avec GnuPG : [une clé OpenPGP sur deux clés de sécurité](#one-openpgp-key).

### Les données de santé {#health-data}

Pour un professionnel de santé, le plan ajoute un hébergeur : en France, qui garde les données de vos patients sur ses serveurs doit être certifié pour cela, et les sceller ne change rien à cette règle. [Données de santé et hébergeur certifié](health-data.md) dit comment en choisir un et comment y diriger chaque serveur qu’utilise Sioul. Votre kit de secours couvre alors aussi le compte de cet hébergeur : son adresse, les codes de secours de sa connexion en deux étapes.

## Deux clés de sécurité qui se reflètent {#mirrored-keys}

Deux clés qui portent les mêmes choses et s’ouvrent avec les mêmes codes PIN : l’une sur votre trousseau, l’autre à la maison. L’une ou l’autre ouvre tout, si bien qu’en perdre une devient une course à faire, et vous apprenez un seul jeu de codes, pas deux. Sioul utilise les clés de sécurité mais ne les prépare jamais (il ne demande jamais le code PIN administrateur, ne charge jamais de clés) : les étapes ci-dessous se font avec les outils de Yubico et GnuPG, un soir calme, les deux clés à portée de main. Les commandes sont celles d’une YubiKey 5 et de `ykman` 5 ; une clé d’une autre marque a son propre outil pour les mêmes étapes. Les sections de Yubico Authenticator sont nommées ici comme dans son guide, en anglais.

### Avant de commencer {#before-you-start}

- **Une YubiKey 5 au micrologiciel 5.2.3 ou plus récent**, les deux : les clés OpenPGP ci-dessous (ed25519 et cv25519) en ont besoin. `ykman info` affiche la version du micrologiciel. Une clé plus ancienne ne prend que des clés RSA, que cette page ne couvre pas.
- **Une clé USB autonome (live)** avec GnuPG et `paperkey` ([étape 1](#one-openpgp-key)), et une seconde clé USB pour le kit.
- **Un soir, les deux clés à portée de main.** Chaque étape finit par un essai ; une étape pas essayée n’est pas faite.

### Les mêmes codes sur les deux {#same-pins}

Une clé de sécurité a plusieurs parties, chacune avec son verrou :

| Partie | À quoi elle sert | Ses verrous | Où les changer |
|---|---|---|---|
| FIDO2 | les sites, les clés d’accès, votre coffre, votre disque | le code PIN FIDO2 | Yubico Authenticator, **Passkeys** ; ou `ykman fido access change-pin` |
| OATH | les codes à six chiffres gardés sur la clé | un mot de passe OATH, facultatif | Yubico Authenticator, **Accounts**, **Manage** ; ou `ykman oath access change` |
| OpenPGP | vos courriels chiffrés | le code PIN (123456 à l’achat), le code PIN administrateur (12345678), le code de réinitialisation (aucun à l’achat) | `ykman openpgp access change-pin`, `change-admin-pin`, `change-reset-code` ; pas dans Yubico Authenticator |
| PIV | S/MIME, si vous en avez besoin ([plus bas](#s-mime)) | le code PIN (123456), le PUK (12345678), une clé de gestion connue de tous | Yubico Authenticator, **Certificates** ; ou `ykman piv access` |
| OTP | un code que la clé tape quand on l’effleure | aucun | Yubico Authenticator, **Slots** |

« Les mêmes » veut dire le code correspondant sur chaque clé : le code PIN FIDO2 est le même sur les deux, le code PIN OpenPGP est le même sur les deux, et ainsi de suite ; FIDO2, OpenPGP et PIV gardent chacun le leur. C’est un compromis, gardé pour sa simplicité : qui apprend un code d’une clé connaît le même code de l’autre. Il coûte peu tant que les deux clés sont rarement dans les mêmes mains, et il vous épargne un second jeu à apprendre.

Réglez chaque valeur sur la première clé, puis tout de suite sur la seconde, dans la même séance, et écrivez-la dans votre coffre et dans le kit avant de ranger les clés. Un changement fait sur une seule clé est un piège pour le jour où vous tenez l’autre. Il en va de même pour chaque changement ensuite : les deux clés, une séance.

Une partie dont vous ne vous servez pas peut être désactivée (Yubico Authenticator, **Toggle applications** ; ou `ykman config usb --disable piv`, par exemple). La partie OTP tape un code à usage unique au moindre effleurement : si aucun de vos services ne s’en sert plus comme seconde étape, `ykman otp delete 1` la vide, et les codes égarés cessent d’atterrir dans vos messages.

### Chaque compte sur les deux, en même temps {#every-account-on-both}

- **Les sites et services qui acceptent une clé de sécurité** (FIDO2, WebAuthn, clés d’accès) : enregistrez la première clé, puis la seconde, dans la même visite, chacune sous son nom (« trousseau », « maison »). Préférez cela à un code partout où un site le propose : un code peut se taper dans une fausse page, une clé de sécurité ne répond qu’au site pour lequel elle a été enregistrée.
- **Les codes à six chiffres gardés sur les clés** (OATH) : quand le site montre son code QR, scannez-le avec la première clé branchée (Yubico Authenticator, **Add account**), puis de nouveau avec la seconde, avant de taper le code qui confirme sur le site. Les codes concordent alors sur les deux clés. Un compte qui n’est que sur une clé reçoit le même traitement : désactivez puis réactivez sa connexion en deux étapes sur le site, qui montre un nouveau code QR. Les codes de secours du site vont dans le kit.
- **Votre disque** : les deux clés, dans la même séance ([plus bas](#disk-and-phone)).

### Une clé OpenPGP, créée une fois, hors des deux {#one-openpgp-key}

Un courriel chiffré pour vous l’est pour une clé. Pour que vos deux clés de sécurité l’ouvrent, elles doivent porter la même clé : elle est donc créée hors des deux, une seule fois, puis chargée sur chacune. Une clé créée sur la clé de sécurité elle-même n’en sort jamais : la seconde clé ne peut pas en recevoir de copie, et le jour où cette clé est perdue ou réinitialisée, les courriels chiffrés pour elle restent fermés.

1. **Démarrez un système autonome, réseau coupé.** Un système autonome (live) démarré depuis une clé USB (Tails, ou l’image live de votre distribution Linux), sans persistance, n’écrit qu’en mémoire : ce que vous y créez disparaît quand il s’éteint. Installez d’abord `paperkey` s’il lui manque, puis débranchez le câble réseau et coupez le Wi-Fi.

2. **Créez la clé.** Dans un terminal de la session autonome :

    ```
    export GNUPGHOME=$(mktemp -d)
    gpg --quick-generate-key "Votre Nom <vous@example.org>" ed25519 cert never
    F=<l’empreinte qu’il affiche>
    gpg --quick-add-uid $F "Votre Nom <autre@example.org>"   # chaque autre adresse
    gpg --quick-add-key $F ed25519 sign 2y
    gpg --quick-add-key $F cv25519 encr 2y
    gpg --quick-add-key $F ed25519 auth 2y
    ```

    La clé principale ne fait que certifier et n’expire jamais ; les trois sous-clés signent, déchiffrent et authentifient, pour deux ans. La phrase de passe que demande GnuPG protège la clé dans cette session et sur le papier : écrivez-la dans le kit.

3. **Sauvegardez-la sur papier.**

    ```
    gpg --armor --export $F > public.asc
    gpg --export-secret-keys $F | paperkey --output key.txt
    cat $GNUPGHOME/openpgp-revocs.d/$F.rev
    ```

    `paperkey` ne garde que la partie secrète, assez courte pour le papier ; la clé publique la ramène à une clé entière. Imprimez ou recopiez `key.txt` deux fois, une par exemplaire du kit, et le certificat de révocation (le fichier `.rev` que GnuPG a fait avec la clé) deux fois aussi : qui le détient peut révoquer votre clé, il reste donc dans le kit. Copiez `public.asc` sur la clé USB du kit : le papier en a besoin pour redevenir une clé, et il est public.

4. **Essayez le papier avant de vous y fier**, maintenant, avant que la session se ferme. Retapez le `key.txt` imprimé dans un nouveau fichier, `typed.txt`, depuis le papier lui-même (`paperkey` remarque une ligne mal tapée), puis refaites la clé dans un dossier GnuPG à part, temporaire, et servez-vous-en :

    ```
    T=$(mktemp -d)
    gpg --dearmor < public.asc > public.gpg
    paperkey --pubring public.gpg --secrets typed.txt --output restored.gpg
    gpg --homedir $T --import restored.gpg
    gpg --homedir $T -K --with-subkey-fingerprint     # les mêmes empreintes que gpg -K
    echo test | gpg --homedir $T --trust-model always --encrypt --armor -r $F > test.asc
    gpg --homedir $T --decrypt test.asc               # demande la phrase de passe, affiche « test »
    echo test | gpg --homedir $T --clearsign | gpg --homedir $T --verify
    ```

    Les empreintes doivent concorder, le message doit revenir, et la signature doit être dite bonne (« Good signature », ou sa traduction). La page de paperkey dit de vérifier la restauration avant de ranger le papier. Si quelque chose échoue, imprimez de nouveau et essayez de nouveau.

5. **Chargez la première clé de sécurité.** Branchez-la, puis :

    ```
    gpg --edit-key $F
    key 1
    keytocard        # choisissez l’emplacement de signature
    key 1
    key 2
    keytocard        # l’emplacement de chiffrement
    key 2
    key 3
    keytocard        # l’emplacement d’authentification
    quit             # et répondez non à « Enregistrer les modifications ? »
    ```

    GnuPG demande la phrase de passe de la clé, puis le code PIN administrateur de la clé de sécurité. `quit` sans enregistrer garde la clé dans cette session : GnuPG ne la remplace par un renvoi vers la carte qu’à l’enregistrement. Vérifiez avec `gpg --card-status` : ses lignes des clés de signature, de chiffrement et d’authentification montrent les empreintes de vos trois sous-clés (`gpg -K --with-subkey-fingerprint` les affiche). `gpg -K` affiche encore `ssb`, pas `ssb>`, puisque rien n’a été enregistré.

6. **Chargez la seconde clé de sécurité.** Débranchez la première, branchez la seconde, et refaites l’étape 5, en finissant cette fois par `save`. Ensuite `gpg -K` doit afficher `ssb>` pour les trois sous-clés : le `>` dit que la partie secrète est maintenant sur une carte, plus dans cette session.

7. **Essayez chaque clé de sécurité seule.** La seconde clé branchée :

    ```
    echo test | gpg --encrypt --armor -r $F > test.asc
    gpg --decrypt test.asc                     # le code PIN, puis « test »
    echo test | gpg --clearsign | gpg --verify  # « Good signature »
    ```

    Puis débranchez-la, branchez la première, lancez `gpg-connect-agent "scd serialno" "learn --force" /bye` pour que GnuPG se serve de la clé branchée, et refaites le déchiffrement et la signature. Chaque clé doit faire les deux seule.

8. **Éteignez la session autonome.** La clé, sa phrase de passe en mémoire, tout part avec elle. Il reste : le papier, en deux exemplaires, et deux clés de sécurité.

9. **De retour sur votre ordinateur**, si vous y utilisez GnuPG : `gpg --import public.asc`, puis `gpg --card-status` avec une clé branchée. GnuPG retient la dernière carte qu’il a vue ; après avoir changé de clé, `gpg-connect-agent "scd serialno" "learn --force" /bye` le dirige vers celle qui est branchée.

10. **Demandez un toucher** sur chaque clé, avec son code PIN administrateur :

    ```
    ykman openpgp keys set-touch sig on
    ykman openpgp keys set-touch dec on
    ykman openpgp keys set-touch aut on
    ```

    (`ykman` avant la version 5.1 appelle l’emplacement de déchiffrement `enc`.) `fixed` au lieu de `on` garde le toucher même contre qui a le code PIN administrateur, jusqu’à ce que la clé soit remplacée. Sioul dit alors quand toucher la clé ([Clé de sécurité](accounts.md#security-key)).

11. **Dans Sioul** : Comptes ▸ Chiffrement ▸ **Utiliser une clé de sécurité**, puis **Importer un fichier…** avec `public.asc`. Sioul connaît chaque clé de sécurité par son numéro de série, et demande une clé par ce numéro quand il signe. Deux clés qui se reflètent n’ont pas encore été essayées dans Sioul.

### Renouveler les sous-clés {#renewing}

Les sous-clés expirent après deux ans, et Sioul le dit un mois avant. Les clés de sécurité n’ont besoin de rien : une date d’expiration vit dans la clé publique. Redémarrez une session autonome, réseau coupé, et faites revenir la clé depuis le papier :

```
gpg --dearmor < public.asc > public.gpg
paperkey --pubring public.gpg --secrets key.txt | gpg --import
gpg --quick-set-expire $F 2y '*'
gpg --armor --export $F > public.asc
```

Retapez d’abord `key.txt` depuis le papier. Puis, dans Sioul, **Importer un fichier…** avec le nouveau `public.asc`, ou **L’envoyer à keys.openpgp.org** et **Chercher une version plus récente** sur vos autres appareils. Le bouton **Renouveler pour deux ans** de Sioul demande que GnuPG tienne la clé principale sur l’ordinateur, ce que ce plan ne fait pas.

### Quand un code PIN est bloqué {#pins-and-holes}

**Le code PIN administrateur d’usine est un trou.** Celui d’une clé neuve est 12345678, écrit dans chaque manuel. Avec lui, qui tient la clé, ou un programme sur un ordinateur où elle est branchée, peut lui donner un nouveau code PIN (`unblock-pin` accepte le code PIN administrateur comme le code de réinitialisation), si bien que votre code PIN ne protège plus rien ; peut désactiver le toucher ; peut y charger d’autres clés. Changez-le en premier.

**Pas de code de réinitialisation, c’est un chemin de retour en moins.** Sans lui, un code PIN bloqué n’a qu’un chemin de retour, le code PIN administrateur, et trois codes administrateur faux le bloquent aussi. Un code de réinitialisation est un second chemin, distinct, pour le code PIN, avec son propre compte d’essais.

Quand un code PIN est bloqué (trois essais faux d’affilée, par défaut) :

- **Le code PIN** : `ykman openpgp access unblock-pin`, avec le code de réinitialisation, ou avec `-a` et le code PIN administrateur ; redonnez-lui son ancienne valeur, pour que les deux clés gardent les mêmes.
- **Le code PIN et le code PIN administrateur** : `ykman openpgp reset` efface la seule partie OpenPGP et remet ses codes d’usine ; les autres parties de la clé ne sont pas touchées. Remettez les codes, les mêmes que ceux de l’autre clé, et rechargez la clé depuis le papier dans une session autonome ([étapes 1, 6 et 7](#one-openpgp-key), la clé ramenée comme dans [Renouveler](#renewing)). Rien n’est perdu : le papier tient la clé.
- **Le code PIN FIDO2** : huit essais faux d’affilée verrouillent FIDO2, et seule sa réinitialisation le déverrouille, ce qui efface ce qu’il tenait. Votre autre clé ouvre toujours tout : réinitialisez celle-ci, puis enregistrez-la de nouveau sur chaque compte.

Disons-le clairement : une clé créée sur la clé de sécurité elle-même, ou gardée seulement là, ne peut pas revenir. Une réinitialisation ou une perte l’emporte, et les courriels chiffrés pour elle restent fermés.

## Votre disque et votre téléphone {#disk-and-phone}

**Le disque d’un ordinateur, sous Linux.** Un disque chiffré avec LUKS peut s’ouvrir avec l’une ou l’autre clé de sécurité et son code PIN, garder une phrase de passe, et avoir une clé de récupération pour le kit. Il faut trois choses : un disque LUKS2 (`sudo cryptsetup luksDump /dev/PARTITION` affiche `Version: 2`), systemd 248 ou plus récent (`systemctl --version`), et une clé FIDO2 avec l’extension `hmac-secret` (`systemd-cryptenroll --fido2-device=list` liste les clés dont il peut se servir ; une YubiKey 5 l’a à partir du micrologiciel 5.2, que les clés OpenPGP plus haut demandent de toute façon). Trouvez la partition chiffrée (`lsblk -f` la nomme `crypto_LUKS`), puis, **une seule clé branchée à la fois**, puisque `--fido2-device=auto` en veut exactement une :

```
sudo systemd-cryptenroll /dev/PARTITION --fido2-device=auto --fido2-with-client-pin=yes   # première clé branchée
sudo systemd-cryptenroll /dev/PARTITION --fido2-device=auto --fido2-with-client-pin=yes   # seconde clé
sudo systemd-cryptenroll /dev/PARTITION --recovery-key                                    # montrée une fois : dans le kit
```

Chacune demande un moyen qui ouvre déjà le disque, votre phrase de passe actuelle. Ajoutez ensuite `fido2-device=auto` à la ligne de la partition dans `/etc/crypttab`, et refaites l’image de démarrage comme le fait votre distribution (`sudo dracut -f` sur Fedora). **Essayez chaque moyen avant d’en retirer un ancien** : démarrez une fois avec la première clé, une fois avec la seconde, une fois avec la phrase de passe, une fois avec la clé de récupération. Seulement ensuite, retirez une phrase de passe dont vous ne voulez plus (`cryptsetup luksRemoveKey`, qui demande cette phrase). Puis **sauvegardez l’en-tête du disque**, la partie à son début qui garde chaque moyen d’entrer, celui de la clé de récupération aussi :

```
sudo cryptsetup luksHeaderBackup /dev/PARTITION --header-backup-file disk-header.img
```

Copiez `disk-header.img` sur la clé USB du kit. Si l’en-tête est abîmé (un outil de partitionnement ou un formatage qui écrit dessus par erreur), aucune phrase de passe, aucune clé de sécurité ni aucune clé de récupération n’ouvre plus le disque ; seule cette sauvegarde le fait revenir. Une sauvegarde d’en-tête s’ouvre avec toute phrase de passe valable au moment où elle a été faite, même une retirée depuis : faites-la une fois les moyens d’entrer arrêtés, et refaites-la après chaque changement.

Sous Windows et macOS, le chiffrement du disque a sa propre clé de récupération : elle va aussi dans le kit.

**Un téléphone.** Son stockage s’ouvre avec son verrouillage d’écran : un long code PIN ou un mot de passe, pas quatre ou six chiffres ([pourquoi](#threat-model)). Il va dans le kit.

## S/MIME {#s-mime}

Sioul n’a pas S/MIME : il signe et chiffre avec OpenPGP seulement. S/MIME est l’autre norme, surtout utilisée au sein des organisations : dans Outlook et Exchange, avec un certificat que l’organisation fournit en général ; dans Apple Mail, sur les appareils qu’une organisation gère ; et par certaines administrations, comme l’administration judiciaire de Basse-Saxe, et certaines banques ([exemples](privacy-security.md#why-sioul-encrypts-mail)).

Pour la plupart des gens, OpenPGP suffit. Le chiffrement ne marche qu’entre deux personnes qui utilisent la même norme, et la plupart des organismes qui écrivent aux particuliers passent par leurs portails plutôt que par l’une ou l’autre. OpenPGP ne demande aucun certificat acheté chaque année, et Sioul donne votre clé à ceux à qui vous écrivez. Quand quelqu’un exige S/MIME, lisez et répondez à ces courriels dans un programme qui l’a, comme Thunderbird.

S’il vous le faut, la clé du certificat peut vivre sur la partie PIV des deux clés de sécurité, créée une fois et chargée sur chacune, comme pour OpenPGP. Changez d’abord le code PIN, le PUK et la clé de gestion de la partie PIV sur les deux clés (les mêmes valeurs sur les deux) :

```
ykman piv access change-pin
ykman piv access change-puk
ykman piv access change-management-key --generate --protect   # une clé au hasard, gardée sur la clé de sécurité derrière son code PIN
```

Puis importez le fichier `.p12` dans lequel le certificat est arrivé, sur chaque clé. Les règles de code PIN et de toucher d’une clé se fixent à son import et ne peuvent plus changer ensuite : choisissez-les donc maintenant. `--touch-policy always` demande un toucher à chaque usage, `--pin-policy always` le code PIN à chaque usage, `once` une fois par session.

```
ykman piv keys import --pin-policy once --touch-policy always 9d smime.p12     # gestion de clés : courriels chiffrés
ykman piv certificates import 9d smime.p12
ykman piv keys import --pin-policy always --touch-policy always 9c smime.p12   # signature numérique
ykman piv certificates import 9c smime.p12
```

Gardez le `.p12` en un seul endroit, sous son propre mot de passe, et ce mot de passe dans le kit.

Un certificat se renouvelle chaque année environ, et **le renouvellement se fait à la main**, sur les deux clés. Importer la nouvelle clé dans 9d écrase l’ancienne, et les courriels chiffrés pour l’ancienne ne s’ouvrent plus avec la clé de sécurité. Déplacez donc d’abord l’ancienne clé et son certificat dans un emplacement retiré vide (82 à 95). Sur une YubiKey au micrologiciel 5.7 ou plus récent :

```
ykman piv certificates export 9d old-9d.pem
ykman piv keys move 9d 82
ykman piv certificates import 82 old-9d.pem
```

Sur un micrologiciel plus ancien, les clés ne se déplacent pas : importez plutôt l’ancien `.p12` dans 82 (`ykman piv keys import 82 old.p12`, puis son certificat). Importez ensuite le nouveau `.p12` dans 9d et 9c comme plus haut, et ouvrez un ancien message pour vérifier avant de ranger les clés.

## Quand quelque chose est perdu {#when-something-is-lost}

Lisez ceci une fois, un jour calme. Le mauvais jour, suivez-le dans l’ordre, et ne faites rien d’autre avant.

### Une clé de sécurité perdue {#a-security-key-lost}

1. **Rien ne presse.** Votre autre clé ouvre tout, puisque les deux étaient enregistrées. Qui trouve la clé perdue a besoin de son code PIN : la partie FIDO2 d’une YubiKey se verrouille après huit codes PIN faux d’affilée, et le code PIN d’une carte OpenPGP, par défaut, après trois.
2. **Retirez la clé perdue de chaque compte** où elle était enregistrée : votre gestionnaire de mots de passe, votre messagerie, vos sites. La liste de votre kit dit où.
3. **Vos courriels chiffrés.** Si votre clé OpenPGP a été créée à l’extérieur et chargée sur vos deux clés de sécurité, rien n’est perdu. Si la clé perdue en tenait la seule copie, les courriels chiffrés pour elle ne s’ouvrent plus : créez une nouvelle clé et révoquez l’ancienne avec son certificat de révocation (avec GnuPG : Sioul ne sait pas encore révoquer une clé).
4. **Avec une seule clé, maintenant perdue** : ouvrez votre gestionnaire de mots de passe avec son code de récupération, pris dans le kit. Bitwarden désactive alors toutes les secondes étapes du compte et crée un nouveau code de récupération : choisissez tout de suite une nouvelle clé de sécurité comme seconde étape, et écrivez le nouveau code dans le kit.
5. **Achetez une remplaçante** : donnez-lui les mêmes codes PIN que l’autre clé, chargez-y votre clé OpenPGP depuis le papier ([comment](#one-openpgp-key)), enregistrez-la partout et inscrivez-la sur votre disque ([comment](#disk-and-phone)).

Ce que Sioul garde sur un ordinateur n’est pas touché : le trousseau l’ouvre toujours. Le moyen de retour d’une clé de sécurité demande cette clé et son code PIN : la clé partie, votre code de récupération reste le moyen de retour.

### Le mot de passe maître oublié {#the-master-password-forgotten}

1. **Rien ne s’arrête tout de suite.** Chaque appareil garde les mots de passe de vos comptes dans son propre trousseau : vos courriels continuent d’arriver, et Sioul n’a besoin du coffre que pour remplir un site ou prendre le mot de passe d’un nouveau compte.
2. **Cherchez une entrée qui ne demande pas le mot de passe maître.** Bitwarden ne peut ni le retrouver ni le réinitialiser, et le dit. Il reste : un appareil où votre coffre est encore ouvert ; une clé de sécurité que Bitwarden connaît comme clé d’accès utilisée pour le chiffrement (elle ouvre aussi le coffre dans Sioul sur un ordinateur) ; l’accès d’urgence, si vous l’avez préparé avec une personne de confiance ; l’indice que vous avez choisi.
3. **Exportez votre coffre** depuis l’endroit où il s’ouvre encore, avant toute autre chose.
4. **Si rien ne l’ouvre**, il faut supprimer le compte et le refaire : vos mots de passe reviennent alors un service après l’autre, par le lien « mot de passe oublié » de chacun, qui écrit à votre messagerie. C’est pourquoi votre messagerie a son propre chemin de retour dans le kit.

### Tous les appareils perdus {#every-device-lost}

Un incendie, un vol, un déménagement qui tourne mal : vos ordinateurs et vos téléphones ont disparu, vos clés de sécurité et votre kit restent.

1. **Votre gestionnaire de mots de passe**, sur un nouvel appareil : son mot de passe maître, puis une clé de sécurité, ou le code de récupération du kit. Sans seconde étape sur le compte, Bitwarden envoie un code à votre messagerie quand vous vous connectez depuis un appareil inconnu : dans ce cas, rejoignez d’abord votre messagerie (étape 2).
2. **Votre messagerie** : son mot de passe pris dans le coffre, ou son propre chemin de retour pris dans le kit.
3. **Installez Sioul** et rejoignez votre partage avec sa phrase de passe ([La mise en place](sharing.md#setting-it-up)). Ce que le partage transporte revient du dossier ; vos courriels, vos agendas et vos contacts reviennent de leurs serveurs ; chaque compte demande son mot de passe une fois, que votre coffre donne.
4. **Une sauvegarde des dossiers de Sioul d’un ordinateur**, si vous en avez gardé une : remettez-la en place. Scellée, elle ne s’ouvre qu’avec un moyen de retour : le trousseau du nouvel ordinateur n’a aucune clé pour elle, Sioul en demande donc un, et le code de récupération du kit l’ouvre.
5. **Les courriels chiffrés** : branchez votre clé de sécurité et choisissez **Utiliser une clé de sécurité** dans Comptes. Une clé qui ne vivait que sur un ordinateur perdu est partie avec lui, sauf si sa copie hors ligne est dans le kit.
6. **Votre téléphone** : installez Sioul et rejoignez le partage de la même façon.

### Un trousseau perdu sur un ordinateur {#a-keyring-lost}

Un système réinstallé ou un trousseau remis à zéro perd la clé qui ouvre ce que Sioul y garde. Sioul le dit avant que sa fenêtre s’ouvre, et propose vos moyens de retour : la phrase de passe gardée, le code de récupération, votre clé de sécurité avec son code PIN. Sans aucun, **Repartir de vos serveurs et de vos autres appareils** met les fichiers scellés de côté et repart. Votre clé OpenPGP créée dans Sioul sur cet ordinateur revient avec un moyen de retour : Sioul garde une copie de sa phrase de passe à côté de la clé, scellée avec tout le reste, si bien que le moyen de retour l’ouvre aussi. Avec **Repartir**, elle est perdue, puisque la clé elle-même est parmi les fichiers mis de côté.

## Les habitudes qui le font tenir {#habits}

- **Enregistrez deux clés de sécurité partout.** Une clé perdue devient alors une course à faire, pas un enfermement.
- **Changez chaque code d’usine, les mêmes sur les deux clés.** La partie OpenPGP d’une YubiKey arrive avec le code PIN 123456 et le code PIN administrateur 12345678, que Yubico dit de changer, et sans code de réinitialisation ; sa partie PIV arrive elle aussi avec des valeurs connues. Les valeurs par défaut sont publiques ([pourquoi](#pins-and-holes)). Un seul jeu de codes pour deux clés, c’est un seul jeu à retenir.
- **Gardez les codes de récupération hors du coffre.** Un coffre ne peut pas garder sa propre clé : Bitwarden demande de garder son code de récupération à l’extérieur, et suggère une copie imprimée.
- **Gardez le kit en deux endroits.** Un incendie, une inondation ou un cambriolage prend un endroit, rarement deux.
- **Mettez le kit à jour quand un code change.** Le code de récupération de Bitwarden change après chaque usage, et un nouveau code de récupération dans Sioul remplace le précédent. Un code périmé est pire qu’aucun, parce qu’on s’y fie.
- **Gardez le chemin de retour de votre messagerie hors de ses propres services.** Un fournisseur dont vous ne pouvez plus ouvrir le cloud une fois enfermé dehors est le mauvais endroit pour sa phrase de récupération ; Proton le dit de la sienne.
- **Créez la clé OpenPGP qui compte hors de la clé de sécurité**, et gardez-en la copie hors ligne, comme le fait le guide de Yubico avant d’importer une clé. Une clé créée sur la carte ne peut pas être copiée ([pas à pas](#one-openpgp-key)).
- **Inscrivez les deux clés dans la même séance**, à chaque fois : un compte, un code, un disque. Une clé enregistrée sur une seule des deux est un trou qu’on découvre le mauvais jour.
- **Gardez une sauvegarde des dossiers de Sioul d’un ordinateur.** Scellée, elle ne craint rien sur n’importe quel disque ou cloud ; le dossier de partage n’est pas une sauvegarde.
- **Activez le chiffrement du disque de votre système, et verrouillez votre session quand vous vous éloignez.** Ce que Sioul garde s’ouvre avec votre session ; rien dans Sioul ne verrouille au-delà ([Vos données restent à vous](privacy-security.md#what-stays-on-your-computer)).
- **Relisez le kit une fois par an**, un jour calme. Vérifiez que chaque code est encore le bon là où le service le montre (Bitwarden montre son code de récupération dans ses réglages). Un plan jamais relu s’éloigne de vos comptes.
- **Que le mot de passe maître reste la seule chose que vous apprenez.** Tous les autres secrets sont écrits quelque part ; le plan tient parce qu’il demande si peu à la mémoire.

**Votre mot de passe maître et le kit.** Si vous craignez de l’oublier (une maladie, une longue pause), écrivez-le dans un seul exemplaire du kit, celui de l’endroit en lequel vous avez le plus confiance. Qui trouve cet exemplaire tient votre coffre : l’autre exemplaire reste donc sans lui.

## Pas encore fait {#not-built-yet}

- **Une copie d’une clé OpenPGP créée dans Sioul**, pour le kit. D’ici là, créez la clé qui compte avec GnuPG et importez-la.
- **Révoquer une clé OpenPGP** depuis Sioul : GnuPG le fait.
- **Un moyen de retour utilisé au démarrage d’un téléphone ou d’une tablette** : on peut l’y garder, mais l’écran qui le demande ne tourne que sur les ordinateurs.
- **La clé racine gardée dans le dossier de partage lui-même**, comme moyen de retour de plus.
- **Votre clé de sécurité pour votre coffre sur Android** : le coffre s’y ouvre avec le mot de passe maître et un code.
- **Un kit rassemblé par Sioul** : vous l’écrivez vous-même, à partir de cette page.
- **S/MIME** : Sioul signe et chiffre avec OpenPGP seulement ([S/MIME](#s-mime)).
- **Deux clés de sécurité qui portent la même clé OpenPGP** n’ont pas encore été essayées dans Sioul ([étape 11](#one-openpgp-key)).
- **Une partie de ceci n’est pas encore essayée sur du vrai matériel** : les clés de sécurité dans les sites et pour votre coffre Bitwarden ([Ce que Sioul ne peut pas protéger](privacy-security.md#what-sioul-cannot-protect)).

## Pourquoi cela fonctionne ainsi {#why-it-works-this-way}

Un verrou qui ne marche que tant qu’on se souvient de tout lâche justement quand on est malade, épuisé ou en deuil. Le W3C nomme les mots de passe à retenir et les codes à recopier comme des obstacles pour les personnes dont la mémoire ou les fonctions exécutives sont atteintes, et les gestionnaires de mots de passe comme un remède (WCAG 2.2, critère 3.3.8). Ce plan demande donc à votre mémoire un seul mot de passe, met le reste dans un coffre pour chaque jour, et sur papier pour le jour où le coffre lui-même est hors d’atteinte. Le papier ne tombe pas en panne comme les appareils : il ne demande ni batterie, ni compte, ni clé, et un incendie en un endroit laisse l’autre exemplaire.

Deux clés de sécurité qui se reflètent suivent la même idée. Les mêmes codes PIN sur les deux demandent à la mémoire un seul jeu, pas deux ; inscrire les deux dans la même séance supprime la question de savoir quelle clé tient quoi ; et une clé créée une fois, gardée sur papier, fait d’une clé perdue ou bloquée une course à faire plutôt qu’une perte. Les menaces viennent d’abord parce que la plus probable est la moins visible : un programme que vous avez lancé vous-même, pas un voleur.

Séparer entrer et revenir permet à chacun d’être aussi solide qu’il doit l’être. Les verrous de chaque jour peuvent être stricts, une clé de sécurité qu’aucune fausse page ne trompe, parce que le chemin de retour ne passe pas par eux. Le chemin de retour peut être simple, un code sur papier, parce qu’il est gardé là où vous seul allez.

??? info "Sources"
    Lues le 3 décembre 2026, sauf celles marquées comme lues le 6 décembre 2026.

    - Bitwarden, « Recovery codes » : ce que fait le code de récupération (il désactive toutes les méthodes de connexion en deux étapes, puis un nouveau est créé), où il se trouve, le conseil d’une copie imprimée, et le code envoyé à votre messagerie depuis un appareil inconnu sans seconde étape : <https://bitwarden.com/help/two-step-recovery-code/>.
    - Bitwarden, « Lost two-step login device » : <https://bitwarden.com/help/lost-two-step-device/>.
    - Bitwarden, « Forgot master password » : Bitwarden ne peut ni y accéder, ni le retrouver, ni le réinitialiser ; l’indice, l’accès d’urgence, un appareil connu ou une clé d’accès : <https://bitwarden.com/help/forgot-master-password/>.
    - Bitwarden, « Log in with passkeys » : une clé d’accès utilisée pour le chiffrement du coffre le déchiffre ; les clés d’accès contournent la connexion en deux étapes : <https://bitwarden.com/help/login-with-passkeys/>.
    - Proton, « How to use a recovery phrase » : douze mots qui réinitialisent le mot de passe et récupèrent les données du compte ; à ne pas garder dans les services de Proton : <https://proton.me/support/recovery-phrase>.
    - Yubico, manuel technique de la YubiKey, « FIDO specifics » : huit codes PIN faux de suite verrouillent l’application FIDO2 ; une réinitialisation détruit ses identifiants : <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-fido.html>.
    - Guide de Yubico Authenticator, « Factory reset » : réinitialiser une application laisse les autres intactes ; ce qu’enlève une réinitialisation FIDO2 : <https://docs.yubico.com/software/yubikey/tools/authenticator/auth-guide/reset.html>.
    - Yubico, « What is PGP? » et la page OpenPGP du manuel technique : le code PIN 123456 et le code PIN administrateur 12345678 par défaut, à changer : <https://developers.yubico.com/PGP/>, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-openpgp.html>.
    - Yubico, les commandes OpenPGP de ykman : le code de réinitialisation ou le code PIN administrateur débloque le code PIN ; une réinitialisation efface toutes les données OpenPGP : <https://docs.yubico.com/software/yubikey/tools/ykman/OpenPGP_Commands.html>.
    - Yubico, « Importing keys » : une sauvegarde de la clé, gardée hors ligne, avant qu’elle aille sur la carte : <https://developers.yubico.com/PGP/Importing_keys.html>.
    - GnuPG, « The GnuPG Smartcard HOWTO » : trois codes PIN faux d’affilée bloquent le code PIN d’une carte OpenPGP : <https://www.gnupg.org/howtos/card-howto/en/ch03s02.html>.
    - W3C, WCAG 2.2, critère de succès 3.3.8 : <https://www.w3.org/TR/WCAG22/#accessible-authentication-minimum>.
    - drduh, « YubiKey Guide » : un système autonome éphémère, réseau coupé ; la clé de certification gardée hors ligne et ne servant qu’à créer, renouveler ou révoquer les sous-clés, sans expiration ; les sous-clés de signature, de chiffrement et d’authentification sur la YubiKey ; une copie sur papier avec paperkey ; le toucher avec `ykman openpgp keys set-touch` ; `gpg-connect-agent "scd serialno" "learn --force" /bye` pour une autre YubiKey ; le renouvellement avec `--quick-set-expire` ; trois codes PIN administrateur faux détruisent les données OpenPGP de la clé ; une sous-clé ne peut pas être recopiée depuis la YubiKey ; après le transfert, les sous-clés affichent `ssb>` ; un essai avec `--encrypt`, `--decrypt` et `--clearsign` ; qui obtient la sauvegarde et la phrase de passe de la clé de certification peut créer des sous-clés. Lu le 6 décembre 2026 : <https://github.com/drduh/YubiKey-Guide>.
    - Manuel de GnuPG, « How to manage your keys » : `--quick-generate-key`, `--quick-add-key`, `--quick-set-expire` avec `*` pour les sous-clés ; `keytocard` ne remplace la clé par un renvoi qu’au `save`, et une clé sur une carte ne peut pas en être retirée. Lu le 6 décembre 2026 : <https://www.gnupg.org/documentation/manuals/gnupg/OpenPGP-Key-Management.html>.
    - Manuel de GnuPG, « Configuration files » : `openpgp-revocs.d` garde les certificats de révocation faits d’avance ; qui peut les lire peut révoquer la clé ; les imprimer. Lu le 6 décembre 2026 : <https://www.gnupg.org/documentation/manuals/gnupg/GPG-Configuration.html>.
    - David Shaw, paperkey : seulement les octets secrets, la clé publique nécessaire pour restaurer, `--pubring` et `--secrets` ; une entrée abîmée détectée ; vérifier la restauration depuis le papier avant de le ranger. Lu le 6 décembre 2026 : <https://www.jabberwocky.com/software/paperkey/>.
    - Yubico, les commandes OpenPGP de ykman, relues le 6 décembre 2026 : `change-reset-code`, `unblock-pin` avec le code de réinitialisation ou le code PIN administrateur, `reset` (toutes les données OpenPGP effacées, codes d’usine remis) : <https://docs.yubico.com/software/yubikey/tools/ykman/OpenPGP_Commands.html>. Et l’aide de `ykman` 5.9.2 elle-même, lue le 6 décembre 2026 : les noms d’emplacements `sig`, `dec`, `aut` ; les règles de toucher `on` et `fixed` ; `piv access change-management-key --generate --protect` ; `piv keys import` ; `config usb --disable`.
    - Guide de Yubico Authenticator, lu le 6 décembre 2026 : ce qu’il gère (comptes OATH, clés d’accès et code PIN FIDO2, certificats PIV avec leur code PIN, leur PUK et leur clé de gestion, emplacements OTP, applications activées ou non ; aucune section OpenPGP), <https://docs.yubico.com/software/yubikey/tools/authenticator/auth-guide/> ; ajouter un compte OATH par code QR, une clé de secours pour chaque compte, des codes TOTP qui concordent d’une clé à l’autre, <https://docs.yubico.com/software/yubikey/tools/authenticator/auth-guide/oath.html>.
    - Yubico, PIV : le code PIN 123456, le PUK 12345678 et la clé de gestion par défaut, <https://developers.yubico.com/PIV/Introduction/Admin_access.html> ; les emplacements 9c (signature numérique) et 9d (gestion de clés, chiffrement des courriels), et les emplacements retirés 82 à 95 qui gardent les anciennes clés de déchiffrement, <https://developers.yubico.com/PIV/Introduction/Certificate_slots.html>. Lus le 6 décembre 2026.
    - Android Developers, « Android Keystore system » : des clés utilisées mais pas extraites, même par une application ou un système compromis ; des clés liées au TEE ou à un élément sécurisé (StrongBox). Lu le 6 décembre 2026 : <https://developer.android.com/privacy-and-security/keystore>.
    - Android Open Source Project, « File-based encryption » : le stockage chiffré par identifiants ne s’ouvre qu’avec le verrouillage d’écran ; essais limités dans le matériel par Weaver ou Gatekeeper, <https://source.android.com/docs/security/features/encryption/file-based> ; « Gatekeeper » : limitation des essais faux dans le TEE, <https://source.android.com/docs/security/features/authentication/gatekeeper> ; « Device state » : un appareil déverrouillé démarre un logiciel non signé par sa racine de confiance, et chaque changement d’état efface les données, <https://source.android.com/docs/security/features/verifiedboot/device-state>. Lus le 6 décembre 2026.
    - Microsoft, « Trusted Platform Module overview » : une clé TPM peut être rendue inaccessible hors de la puce, et la puce résiste aux essais. Lu le 6 décembre 2026 : <https://learn.microsoft.com/en-us/windows/security/hardware-security/tpm/trusted-platform-module-overview>.
    - systemd, `systemd-cryptenroll` : `--fido2-device=auto`, `--fido2-with-client-pin`, le toucher demandé par défaut, `--recovery-key` comme chemin de retour quand un jeton est perdu, un moyen existant demandé avant d’inscrire, `fido2-device=auto` dans `/etc/crypttab` ; des volumes LUKS2 seulement ; `--fido2-device=` ajouté dans la version 248 ; des jetons qui doivent gérer `hmac-secret` ; `auto` demande exactement un jeton branché. Lu le 6 décembre 2026 : <https://www.freedesktop.org/software/systemd/man/latest/systemd-cryptenroll.html> ; et `crypttab`, `fido2-device=` ajouté dans la version 248, <https://www.freedesktop.org/software/systemd/man/latest/crypttab.html>.
    - cryptsetup, `luksHeaderBackup` : une sauvegarde de l’en-tête et de la zone des emplacements de clés ; la sauvegarde et une phrase de passe valable au moment où elle a été faite ouvrent les données, <https://man7.org/linux/man-pages/man8/cryptsetup-luksHeaderBackup.8.html> ; la FAQ de cryptsetup : un en-tête ou une zone d’emplacements abîmés peuvent rendre le déchiffrement impossible, et une sauvegarde de l’en-tête y remédie, <https://gitlab.com/cryptsetup/cryptsetup/-/wikis/FrequentlyAskedQuestions>. Lus le 6 décembre 2026.
    - Bitwarden, « Log in with passkeys », relu le 6 décembre 2026 : un navigateur et un authentificateur qui gèrent tous deux PRF, le chiffrement réglé pour cette clé d’accès ; l’application web et l’extension pour les navigateurs basés sur Chromium ; jusqu’à cinq clés d’accès ; pas avec Require SSO, les appareils de confiance ni Key Connector ; sans chiffrement, le mot de passe maître est encore demandé, <https://bitwarden.com/help/login-with-passkeys/>. La page de Bitwarden sur la connexion en deux étapes avec une clé FIDO2 : le mot de passe maître d’abord, puis la clé ; la connexion en deux étapes n’est pas demandée pour déverrouiller un coffre déjà connecté, <https://bitwarden.com/help/setup-two-step-login-fido/>.
    - Yubico, manuel technique : les algorithmes ECC de l’application OpenPGP, ajoutés au micrologiciel 5.2.3, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-openpgp.html> ; l’extension FIDO2 `hmac-secret` à partir du micrologiciel 5.2, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-fido.html> ; les clés PIV déplacées d’un emplacement à l’autre à partir du micrologiciel 5.7, pour garder les anciennes clés de chiffrement des anciens messages, <https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-firmware-5.7.html>. Lus le 6 décembre 2026.
    - SDK de Yubico, « PIN, touch, and biometric policies » : la règle de toucher est une vérification de présence ; les règles de code PIN et de toucher se fixent à la création ou à l’import et ne peuvent plus changer ensuite, <https://docs.yubico.com/yesdk/users-manual/application-piv/pin-touch-policies.html> ; les commandes PIV de ykman : `keys import` avec `--pin-policy` et `--touch-policy`, `keys move`, <https://docs.yubico.com/software/yubikey/tools/ykman/PIV_Commands.html>. Lus le 6 décembre 2026.
    - Manuel de GnuPG, `--list-secret-keys` : un `>` après `sec` ou `ssb` veut dire que la clé est gardée sur une carte à puce. Lu le 6 décembre 2026 : <https://www.gnupg.org/documentation/manuals/gnupg/Operational-GPG-Commands.html>.
    - Android Open Source Project, « Application sandbox » : chaque application avec son propre identifiant d’utilisateur et son processus ; par défaut, les applications ne peuvent pas interagir entre elles. Lu le 6 décembre 2026 : <https://source.android.com/docs/security/app-sandbox>.
    - OpenKeychain, FAQ : des clés chiffrées avec leur propre mot de passe ; « No app without root privileges besides OpenKeychain can ever access the keys stored in OpenKeychain’s database » ; les YubiKey en USB et en NFC. Lu le 6 décembre 2026 : <https://www.openkeychain.org/faq/>.
    - Google Project Zero, « A deep dive into an NSO zero-click iMessage exploit », 15 décembre 2021 : aucune action de la personne n’est nécessaire. Lu le 6 décembre 2026 : <https://projectzero.google/2021/12/a-deep-dive-into-nso-zero-click.html>.
    - Les programmes qui tournent en votre nom : le Cargo Book, « Build Scripts » (`build.rs` compilé et lancé juste avant la construction du paquet), <https://doc.rust-lang.org/cargo/reference/build-scripts.html> ; npm, « scripts » (`preinstall`, `install` et `postinstall` lancés par `npm install`), <https://docs.npmjs.com/cli/v11/using-npm/scripts>. Lus le 6 décembre 2026.
    - Les fuites des dépôts des organismes et les conseils de l’ANSSI, de la CNIL et du NIST, chacun avec sa source : [Pourquoi Sioul chiffre les courriels](privacy-security.md#why-sioul-encrypts-mail).
