
# Installer {#install}

## Télécharger {#download}

Les paquets de chaque version sont sur [la page des versions](https://github.com/aurelienpierre/sioul/releases/latest), construits par GitHub à partir des sources de cette version :

| Système | Paquet | Comment |
|---|---|---|
| Windows 10 et 11 (64 bits) | `sioul-<version>-setup.exe` | Lancez-le. Windows peut dire qu’il ne connaît pas l’éditeur, car le paquet n’est pas encore signé : **Informations complémentaires**, puis **Exécuter quand même**. |
| macOS 13 et plus récent, puces Apple et Intel | `Sioul-<version>-macos-universal.dmg` | Ouvrez-le et glissez Sioul dans Applications. Il n’est pas encore notarié : la première fois, ouvrez-le depuis Applications, puis **Réglages Système ▸ Confidentialité et sécurité ▸ Ouvrir quand même**. |
| Linux, toute distribution (64 bits) | `Sioul-<version>-x86_64.AppImage` | Rendez-le exécutable (`chmod +x Sioul-*.AppImage`), puis lancez-le. Sur Ubuntu 24.04 et plus récent, ses sites tournent sans le bac à sable de Chromium : préférez-y le Flatpak. |
| Linux, avec Flatpak | `Sioul-<version>.flatpak` | `flatpak install --user Sioul-<version>.flatpak` : l’environnement KDE et Qt WebEngine viennent de Flathub. |
| Android 9 et plus récent, téléphones et tablettes 64 bits | `Sioul-<version>-android-arm64.apk` | Téléchargez-le sur le téléphone ou la tablette, et ouvrez-le : [Sur Android](#on-android). |

Le paquet de chaque ordinateur contient aussi la ligne de commande, `sioul` ([plus bas](#the-command-line)). Ces premiers paquets ont été construits et testés par GitHub, mais peu de personnes les ont encore lancés : un mot dans les [tickets GitHub](https://github.com/aurelienpierre/sioul/issues) aide.

### La ligne de commande {#the-command-line}

La ligne de commande, `sioul`, est dans le paquet de chaque ordinateur, à côté de la fenêtre (`sioul-app`) ; le paquet Android n’en a pas, si bien qu’un agent d’IA se connecte à Sioul sur un ordinateur ([Avec un agent d’IA](ai-agent.md)). Sioul la lance lui-même, depuis le dossier de sa fenêtre, pour entraîner votre filtre à indésirables de lui-même. Pour l’appeler vous-même :

| Paquet | Où est `sioul`, et comment l’appeler |
|---|---|
| Installateur Windows | `sioul.exe`, à côté de `sioul-app.exe`, dans le dossier où Sioul a été installé : `%LOCALAPPDATA%\Programs\Sioul` quand il est installé pour vous seul, comme le fait l’installateur sauf s’il est lancé en administrateur, sinon `C:\Program Files\Sioul`. Il n’est pas ajouté au `PATH` : donnez son chemin complet. |
| Image disque macOS | `/Applications/Sioul.app/Contents/MacOS/sioul`, une fois Sioul dans Applications. |
| Flatpak | `flatpak run --command=sioul com.aurelienpierre.Sioul`, suivi de ce que vous taperiez après `sioul` : elle tourne dans le bac à sable du Flatpak, avec les réglages et les données de la fenêtre. |
| AppImage | dans l’AppImage, qui ne lance que la fenêtre : `./Sioul-<version>-x86_64.AppImage --appimage-extract` la déballe dans un dossier `squashfs-root`, où `squashfs-root/usr/bin/sioul` est la ligne de commande. |
| Construit à partir des sources | `sioul`, dans `~/.local/bin` une fois installé comme le dit [Dans votre menu d’applications](#into-your-application-menu). |
| Android | aucune. |

Ces façons de l’appeler découlent de la façon dont chaque paquet est fait ; aucune n’a encore été essayée par une personne.

## Ressources nécessaires {#resources-needed}

Mesuré sur un ordinateur Linux à 8 cœurs, Sioul et tous les processus qu’il lance comptés ensemble (la mémoire en PSS : chaque page partagée comptée une fois), le 6 octobre 2026, et le 9 octobre pour la mémoire de Sioul seul :

| | Mémoire | Processeur |
|---|---|---|
| **Sioul seul** : un profil inventé, aucun site ouvert, pendant cinq minutes | environ 80 Mo au repos, 190 Mo une fois chaque page ouverte, en un seul processus | presque rien au repos (0,2 % d’un cœur) |
| **Sioul au quotidien** : une vraie boîte de courriel, des notes et des tâches, et trois sites ouverts en temps réel, pendant trois minutes | environ 1,15 Go en tout : le processus de Sioul 0,4 Go, les pages des trois sites 0,7 Go | moins de 1 % d’un cœur la plupart du temps (la moitié du temps moins de 0,4 %), quelques secondes jusqu’à 40 % d’un cœur de temps en temps |

- **Ce qui n’est pas ouvert ne coûte rien.** Chaque page de la fenêtre, chaque formulaire et chaque menu est fait la première fois que vous l’ouvrez, le moteur qui affiche les sites démarre avec le premier site ouvert, et ce qui liste caméras et micros avec le premier appel. Une page qui n’a pas été affichée depuis un moment est libérée, après quinze minutes sur un ordinateur et deux sur un téléphone, sauf si elle contient des mots en cours de saisie, une boîte de dialogue ouverte ou un son en lecture, et revient telle que vous l’avez laissée ; les chiffres de cette section ont été mesurés avant cela. Le 4 octobre, avant cela, Sioul seul prenait 280 Mo, et 1,9 Go au quotidien (son propre processus 0,7 Go).
- **Les sites sont la part lourde.** Le moteur qui les affiche prend environ 75 Mo dans le processus de Sioul, une fois, quel que soit leur nombre. Chacun gardé ouvert coûte ce que coûte un onglet de navigateur, 150 à 350 Mo, et le processeur qu’utilise sa page : une messagerie qui se tient à jour toute seule est la plus active.
- **Disque** : quelques mégaoctets lus et écrits en quelques minutes.
- **Fenêtre fermée**, le veilleur des rappels (Paramètres ▸ Rappels) prend 10 Mo et presque pas de processeur.
- **Sur un téléphone** (Android, un téléphone de 2019) : environ 200 Mo quand Sioul est à l’écran et 140 Mo une fois mis de côté, avec presque pas de processeur alors ; chaque page s’ouvre en 0,1 à 0,5 s la première fois, puis tout de suite.
- **Ce qu’il faut prévoir** : 4 Go de mémoire pour Sioul et quelques sites à côté de vos autres programmes, 8 Go pour garder beaucoup de sites ouverts ; sans sites, Sioul demande très peu. N’importe quel processeur des dix dernières années.

### Une journée à côté d’autres applications {#a-day-beside-other-apps}

Mesuré les 7 et 8 novembre 2026, en usage quotidien, avec les applications qu’on laisse ouvertes à côté.

**Sur un ordinateur portable à 8 cœurs**, la fenêtre de Sioul ouverte 17 heures, son temps de processeur sur toute sa vie (`ps`) :

| Application | Processus | Charge moyenne | Mémoire résidente |
|---|---|---|---|
| **Sioul** | 1 | **3,7 % d’un cœur** (moins de 0,5 % du processeur) | **651 Mo** |
| Signal Desktop | 9 | 2,4 % d’un cœur | 1,4 Go |
| VS Code | 27 | 3,4 % d’un cœur | 4,3 Go |
| Chromium | 28 | 5,1 % d’un cœur | 5,2 Go |

La mémoire est additionnée sur les processus de chaque application ; les pages qu’ils partagent sont comptées dans chacun, ce qui avantage un peu le processus unique de Sioul.

Ce qui prenait le temps de Sioul au repos, c’était du travail refait pour rien :
- le Porche refait chaque fois qu’une adresse de courriel faisait le point, toutes les cinq minutes chacune, même sans rien de nouveau ;
- chaque événement de chaque agenda relu et analysé plusieurs fois par minute ;
- les fichiers partagés regardés toutes les deux secondes ;
- un site laissé à l’écran dessiné soixante fois par seconde pendant que la fenêtre était cachée dans la zone de notification ;
- et, dans l’échange de chaque minute avec vos autres appareils, une nouvelle session chiffrée avec le trousseau du système, toute la mémoire de ce qui est partagé relue et réécrite, et chaque fichier partagé haché à nouveau.

Depuis les 10 et 11 novembre 2026, chacun ne se fait que quand quelque chose a changé, et rien n’est dessiné pour une fenêtre cachée.

### Au repos, avant et après ce travail {#at-rest-before-and-after-that-work}

Mesuré le 11 novembre 2026 sur le même ordinateur portable, avec le même vrai profil : plusieurs adresses de courriel, des agendas, des contacts, des notes, des sites gardés ouverts, et le partage avec un téléphone. La fenêtre de chaque version a été ouverte, puis laissée tranquille. Ses processus ont été lus toutes les cinq secondes (`/proc`) pendant dix minutes, à partir de deux minutes après son ouverture. La charge est en % d’un cœur :

| Version | La fenêtre en tout | Son propre processus | Les pages de ses sites | Le veilleur des rappels |
|---|---|---|---|---|
| 8 novembre | 2,95 % | environ 1,2 % | environ 1,8 % | 0,17 % |
| 11 novembre, matin | 1,24 % | 1,09 % | 0,15 % | 0,03 % |
| **11 novembre, soir** | **1,1 %** | **0,9 %** | **0,2 %** | **0,05 %** |

- **Les pages des sites ont le plus baissé.** Un site ne dessine plus quand la fenêtre n’est pas en vue.
- **Le propre processus de la fenêtre** varie d’une minute à l’autre : de 0,2 % à 1,4 % d’un cœur dans la dernière mesure. Avant ce travail, l’échange de chaque minute avec les autres appareils en faisait plus de la moitié. Sur des données inventées, cet échange prend maintenant 63 ms du processeur là où il en prenait 155, et un Porche sans rien de nouveau 10 ms là où il en prenait environ 40.
- **Le téléphone**, le même soir, en charge et écran allumé, se tenait au pas de l’ordinateur toutes les deux minutes, son rythme le plus soutenu. Les trois processus de Sioul y ont pris 0,8 % d’un cœur, presque tout dans l’étape d’arrière-plan ; sa fenêtre, mise de côté, 0,02 %.

Une moyenne sur toute une journée, à mettre à côté de celle de Signal dans le tableau ci-dessus, sera mesurée à nouveau en usage quotidien.

**Sur un téléphone** (Android 16, huit cœurs basse consommation, en 5G), 16 heures 20 hors de son chargeur, dont 14 heures 22 écran éteint, d’après l’estimation d’Android lui-même (`dumpsys batterystats`) :

| Application | Batterie | Radio mobile tenue active |
|---|---|---|
| **Sioul** : le courriel de plusieurs adresses, les agendas, les contacts, les SMS et les appels, l’échange avec l’ordinateur | **38 mAh, 0,7 % de la batterie** | 53 minutes |
| La synchronisation des contacts et agendas du système | 6 mAh | 14 minutes |
| Proton Mail | 5 mAh | 2 minutes |
| Signal | 4 mAh | 6 minutes |
| L’écran | 234 mAh | |

Sioul a consommé le plus des applications de ce téléphone, puisqu’il fait le travail de plusieurs, et il est resté sous 1 % de la batterie pour la journée. L’estimation d’Android laisse de côté la radio mobile, et c’est Sioul qui l’a tenue éveillée le plus longtemps : son étape d’arrière-plan réveillait le téléphone environ toutes les cinq minutes. Depuis le 10 novembre 2026, tant que rien ne se passe, qu’aucun autre de vos appareils ne sert, qu’aucun médicament n’est prévu dans la semaine et que le téléphone ne filtre pas les appels, ses coups d’œil passent à dix minutes, puis quinze, chacun avec son courriel : quatre réveils par heure au lieu de douze, d’après le compte du code, à mesurer à nouveau sur le téléphone.

La mesure peut être refaite sur n’importe quel ordinateur : `tools/measure-load.py`, `tools/measure-memory.py` et `tools/measure-idle.py` dans les sources ([building.md, en anglais](https://github.com/aurelienpierre/sioul/blob/main/docs/building.md#measuring-the-load)).

## Ou le construire à partir de ses sources {#or-build-it-from-its-sources}

La suite de cette page construit Sioul à partir de ses sources : pour les distributions Linux qui n’ont pas encore de paquet, et pour suivre les derniers changements.

## Ce qu’il faut {#what-it-needs}

- **Rust** 1.92 ou plus récent, avec Cargo.
- **Un compilateur C++** : la fenêtre est en partie écrite en C++.
- **Les fichiers de développement de D-Bus**, sur Linux : pour le trousseau du système, où vont les mots de passe, et pour les notifications.
- **Les fichiers de développement de pcsc-lite**, sur Linux : pour les clés de sécurité qui portent votre clé OpenPGP.
- **Qt 6.9 ou plus récent** (Sioul est construit et utilisé avec Qt 6.11), avec ces modules : Qt Declarative (QML et Qt Quick), Qt WebEngine avec Qt WebChannel et Qt PDF, Qt Multimedia, Qt Positioning, Qt Location et Qt Image Formats.

En option, et installables plus tard :

- **ClamAV**, pour faire vérifier les pièces jointes avant qu’elles s’ouvrent. Sans lui, Sioul vous dit qu’un fichier ne sera pas vérifié, et demande avant de l’ouvrir.
- **Tesseract et Poppler**, pour lire le courrier papier que vous scannez. Sans eux, les scans attendent, non lus. Voir [Les papiers et les lettres](papers.md#paper-letters).

## Sur Linux {#on-linux}

### Les paquets {#the-packages}

=== "Fedora"

    ```
    sudo dnf install git rust cargo gcc-c++ dbus-devel pcsc-lite-devel \
        qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtwebengine-devel \
        qt6-qtwebchannel-devel qt6-qtpdf-devel qt6-qtpositioning-devel \
        qt6-qtmultimedia-devel qt6-qtlocation qt6-qtimageformats
    ```

    En option : l’antivirus, puis ses signatures, tenues à jour :

    ```
    sudo dnf install clamav clamav-update
    sudo freshclam
    sudo systemctl enable --now clamav-freshclam
    ```

    En option : la lecture du courrier papier, en français et en anglais :

    ```
    sudo dnf install tesseract tesseract-langpack-fra poppler-utils
    ```

=== "Debian, Ubuntu, Arch"

    Les fichiers de développement de D-Bus et de pcsc-lite (Debian et Ubuntu : `libpcsclite-dev` ; Arch : `pcsclite`), un compilateur C++, et Qt 6.9 ou plus récent avec les modules ci-dessus, et leurs modules QML. Les distributions les nomment différemment : Debian et Ubuntu `qt6-…-dev` et `qml6-module-…`, Arch `qt6-…`. Votre version de la distribution doit fournir Qt 6.9 ou plus récent.

    Rust depuis [rustup.rs](https://rustup.rs) quand celui de votre version est plus ancien que 1.92.

Sioul est développé sur Fedora : les autres systèmes n’ont pas été essayés. S’il manque un module, la construction s’arrête, ou la fenêtre ne s’ouvre pas et Qt nomme le module manquant dans ses messages (`QT_FORCE_STDERR_LOGGING=1 sioul-app` les affiche dans le terminal). Un mot dans les [tickets GitHub](https://github.com/aurelienpierre/sioul/issues) aide alors la personne suivante.

### Construire {#building}

```
git clone https://github.com/aurelienpierre/sioul.git
cd sioul
cargo build --release -p sioul-cli -p sioul-app
```

Elle construit `sioul`, la ligne de commande, et `sioul-app`, la fenêtre, d’un seul coup : les bibliothèques qu’elles partagent ne sont compilées qu’une fois. La première construction télécharge et compile quelques centaines de bibliothèques : elle prend un moment, et quelques gigaoctets de disque.

### Dans votre menu d’applications {#into-your-application-menu}

```
install -Dm755 target/release/sioul-app ~/.local/bin/sioul-app
install -Dm755 target/release/sioul ~/.local/bin/sioul
install -Dm644 data/com.aurelienpierre.Sioul.desktop ~/.local/share/applications/com.aurelienpierre.Sioul.desktop
install -Dm644 data/com.aurelienpierre.Sioul.metainfo.xml ~/.local/share/metainfo/com.aurelienpierre.Sioul.metainfo.xml
mkdir -p ~/.local/share/icons && cp -r data/icons/hicolor ~/.local/share/icons/
```

Sioul apparaît alors dans votre menu d’applications sous le nom « Sioul ». La ligne de commande `sioul` vaut la peine d’être installée aussi, à côté de `sioul-app` : les rappels s’en servent quand la fenêtre est fermée ([Paramètres](settings.md#reminders)), et votre filtre à indésirables apprend de lui-même par elle.

Installez juste après avoir construit. Si vous lancez les tests de Sioul (`cargo test`) entre les deux, ils laissent dans `target/release/` des programmes construits pour les tests, qui ne gardent aucun mot de passe : construisez à nouveau avant d’installer. `tools/install.sh` fait les constructions et les installations d’un coup, et refuse un programme construit pour les tests.

### Mettre à jour {#updating}

Dans le dossier `sioul` : `git pull`, puis à nouveau la ligne `cargo build` et les lignes de [Dans votre menu d’applications](#into-your-application-menu), ou `tools/install.sh`. Vos réglages et vos données sont gardés à part du programme, dans vos propres dossiers : ils restent tels quels.

## L’essayer d’abord sur des courriels inventés {#trying-it-on-invented-mail-first}

Depuis le dossier `sioul`, la ligne de commande peut montrer le Porche sur quelques courriels inventés, sans aucun compte :

```
cargo run -q -- --config examples/demo.toml porch
```

## Sur Windows {#on-windows}

Pas encore essayé. Les étapes, pour qui veut :

1. Rust, par [rustup](https://rustup.rs), avec les outils de construction de Microsoft (MSVC).
2. Qt 6.9 ou plus récent depuis l’installateur en ligne de Qt, pour MSVC 2022 64 bits, avec les modules ci-dessus, et le dossier `bin` de Qt dans votre `PATH`.
3. `cargo build --release -p sioul-app`.
4. `windeployqt --release --qmldir crates\sioul-app\qml --qmldir crates\sioul-app\qml-desktop target\release\sioul-app.exe` rassemble Qt à côté du programme, l’icône de la zone de notification comprise. `packaging\windows\sioul.iss` fait un installateur avec Inno Setup.

Sur Windows, les pièces jointes sont vérifiées par Microsoft Defender, par son interface d’analyse (Antimalware Scan Interface). Les rappels ne viennent que tant que la fenêtre est ouverte. Tesseract, pour lire le courrier scanné, est trouvé là où son installateur le met (Program Files, ou votre propre AppData quand il est installé pour vous seul), même s’il n’est pas ajouté au `PATH`.

## Sur macOS {#on-macos}

Pas encore essayé. Les étapes sont dans [packaging/macos/README.md (en anglais)](https://github.com/aurelienpierre/sioul/blob/main/packaging/macos/README.md) : Qt 6.9 ou plus récent depuis l’installateur en ligne de Qt, Rust depuis rustup, puis `cargo build --release -p sioul-app -p sioul-cli` et un paquet fait avec `macdeployqt` ; la construction automatique sur GitHub peut faire le même `.dmg` quand on la lance à la main. ClamAV depuis Homebrew (`brew install clamav`) vérifie les pièces jointes quand il est là. Le paquet n’est pas encore signé : macOS vous demande de confirmer la première ouverture (clic droit, Ouvrir).

## Sur Android {#on-android}

Pour les téléphones et tablettes 64 bits sous Android 9 ou plus récent. Sioul n’est pas dans une boutique d’applications : son APK, `Sioul-<version>-android-arm64.apk`, est sur [la page des versions](https://github.com/aurelienpierre/sioul/releases/latest).

1. Sur le téléphone ou la tablette, ouvrez la page des versions et téléchargez l’APK.
2. Ouvrez-le. Android demande si votre navigateur (ou votre gestionnaire de fichiers) peut installer des applications : autorisez-le, puis **Installer**. Play Protect, si le téléphone l’a, peut dire qu’il ne connaît pas l’application.
3. Chaque version est signée de la même clé, celle de Sioul : la suivante s’installe par-dessus, vos données gardées.
4. **Les paramètres restreints** : depuis Android 13, Android tient certains réglages à l’écart d’une application installée depuis un fichier : l’accès aux notifications et, depuis Android 15, les autorisations des SMS. La première fois que Sioul les demande, Android peut répondre « Paramètre restreint » ; c’est seulement ensuite que les infos de l’application Sioul proposent, sous ⋮ (en haut), **Autoriser les paramètres restreints**, confirmé avec votre code ; demandez ensuite de nouveau dans Sioul. Sioul dit ces étapes, dans leur ordre, là où il les demande, dans le résultat de l’ajout et sur le Porche, avec **Infos de l’application Sioul**. Dans **Paramètres ▸ Appareils**, la carte de ce téléphone a aussi **Paramètres restreints d’Android** : les trois mêmes étapes, un bouton pour chacune, chacune cochée dès que Sioul voit qu’elle a réussi.

Ce que Sioul demande ensuite, et ce qui change à l’usage : [Sur un téléphone ou une tablette](first-steps.md#on-a-phone). Comment l’APK est construit, par GitHub ou à la main, et ce qui diffère sur Android : les [notes sur Android (en anglais)](https://sioul.aurelienpierre.com/dev/android.html).

## Ensuite {#next}

[Pour commencer](getting-started.md) : la base mise en place en six étapes, et une première journée calme avec elle.

[La fenêtre et les connexions](first-steps.md) : la fenêtre et ses touches, et la connexion chez chaque fournisseur.
