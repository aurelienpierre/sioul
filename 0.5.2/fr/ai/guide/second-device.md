
# Un deuxième appareil {#a-second-device}

Une première journée se vit sur un seul appareil. Quand un deuxième arrive (un téléphone à côté d’un ordinateur, un portable à côté du bureau), cette page l’accorde aux autres. Chaque appareil garde toutes ses données et fonctionne sans les autres ; trois choses les tiennent accordés, chacune à sa façon.

| Quoi | Comment cela parvient à vos autres appareils |
|---|---|
| Les courriels, les contacts, les événements et les tâches | par leurs propres serveurs, comme avec n’importe quel logiciel |
| Ce que Sioul garde sur l’appareil : vos paramètres, vos comptes (jamais leurs mots de passe), vos heures, qui peut vous joindre, les liens entre les choses, les brouillons, et ses propres listes (projets, budgets…) | par le **partage** de Sioul : un dossier qui porte des changements scellés |
| Votre dossier de notes | par sa propre application de synchronisation, ou par le partage une fois que vous l’activez |

Une application de synchronisation que vous utilisez déjà porte le dossier du partage (Nextcloud, Dropbox, Syncthing, Google Drive, OneDrive, ou une autre), ou bien Sioul le porte lui-même quand vous avez un compte Nextcloud. Chaque changement est chiffré sur votre appareil avant d’y être écrit, avec une clé faite d’une phrase de passe que vous choisissez : le dossier et son serveur ne peuvent rien lire. Il n’y a aucun serveur à nous.

## Sur le premier appareil : commencer le partage {#start-sharing}

1. Ouvrez **Paramètres ▸ Partage**, et trouvez **Entre vos appareils**.
2. **Dossier** : choisissez un dossier dans celui que votre application de synchronisation porte, par exemple un nouveau dossier `Sioul` dans votre dossier Nextcloud. Avec un compte Nextcloud dans Sioul, vous pouvez choisir à la place **Sioul le tient à jour avec votre Nextcloud**, sans application de synchronisation.
3. **Phrase de passe**, puis **Encore une fois** : quelques mots que vous n’oublierez pas, au moins 12 caractères.
4. **Partager**.

!!! warning "Une phrase de passe perdue ne se retrouve pas"
    Elle n’est jamais envoyée nulle part : personne ne peut donc la retrouver pour vous. Si elle est perdue, arrêtez le partage sur chaque appareil et recommencez avec un nouveau dossier. Rien n’est perdu sur vos appareils.

## Sur le nouvel appareil : rejoindre {#join}

Installez Sioul et ouvrez-le ([Installer](install.md)). Son Porche propose **Rejoindre vos autres appareils**, par trois chemins :

- **Se connecter à Murena**, ou **Se connecter à un autre Nextcloud** : la page de connexion de votre Nextcloud s’ouvre dans votre navigateur, puis Sioul y trouve votre dossier de partage.
- **J’utilise une application de synchronisation** : choisissez le même dossier, tel que votre application de synchronisation le montre sur cet appareil.

Tapez votre phrase de passe, une fois, et choisissez **Rejoindre**. Un premier échange apporte vos paramètres, vos comptes et vos heures. Les mots de passe ne voyagent jamais : **Reste à vous connecter sur cet appareil** liste les comptes qui demandent le leur, les courriels surtout. Donnez à chacun son mot de passe dans **Comptes**.

Sur un ordinateur qui partage déjà, **Ajouter un appareil**, dans le même panneau, dit ce dont le nouvel appareil a besoin.

## À quoi vous attendre {#what-to-expect}

- **Vos règles vous suivent.** Les heures, qui peut vous joindre et le « ne pas déranger » réglés sur un appareil valent sur les autres, le plus souvent en quelques minutes.
- **Chaque appareil choisit ce qui voyage depuis lui**, partie par partie, sous **Ce qui voyage depuis cet appareil** ([Ce qui voyage depuis cet appareil](sharing.md#what-travels-from-this-device)).
- **Mettez vos appareils à jour ensemble quand vous le pouvez.** Des appareils sur des versions différentes continuent de partager, mais une partie dont la forme est plus récente que ce qu’un appareil sait lire attend sur cet appareil jusqu’à sa mise à jour ([Des appareils sur des versions différentes](sharing.md#devices-on-different-versions)).
- **Sur Android**, une application de synchronisation n’apporte souvent les changements que toutes les demi-heures. Quand le dossier est sur votre Nextcloud, Sioul y lit lui-même les nouvelles de vos autres appareils : chaque minute tant qu’il est à l’écran ou qu’un autre de vos appareils est utilisé, et sinon toutes les quelques minutes en arrière-plan.
- **Un téléphone n’est pas un ordinateur.** Ce qui vient sur un téléphone, et ce que seul un ordinateur dit, se trouve dans [Sur un téléphone ou une tablette](first-steps.md#on-a-phone).

La suite : [Partager entre vos appareils](sharing.md), qui dit aussi ce que le partage protège et ce qu’il ne peut cacher.
