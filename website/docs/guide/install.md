---
description: Download Sioul for Windows, macOS, Linux or Android, or build it from its sources.
---

# Install

## Download

The packages of each version are on [the releases page](https://github.com/aurelienpierre/sioul/releases/latest), built by GitHub from that version's sources:

| System | Package | How |
|---|---|---|
| Windows 10 and 11 (64-bit) | `sioul-<version>-setup.exe` | Run it. Windows may say it does not know the publisher, as the package is not signed yet: **More info**, then **Run anyway**. |
| macOS 13 and later, Apple silicon and Intel | `Sioul-<version>-macos-universal.dmg` | Open it, and drag Sioul into Applications. It is not notarised yet: the first time, open it from Applications, then **System Settings ▸ Privacy & Security ▸ Open Anyway**. |
| Linux, any distribution (64-bit) | `Sioul-<version>-x86_64.AppImage` | Make it executable (`chmod +x Sioul-*.AppImage`), then run it. On Ubuntu 24.04 and later, its sites run without Chromium's sandbox: prefer the Flatpak there. |
| Linux, with Flatpak | `Sioul-<version>.flatpak` | `flatpak install --user Sioul-<version>.flatpak`: the KDE runtime and Qt WebEngine come from Flathub. |
| Android 9 and later, 64-bit phones and tablets | `Sioul-<version>-android-arm64.apk` | Download it on the phone or the tablet, and open it: [On Android](#on-android). |

Each computer's package comes with the command line, `sioul` ([below](#the-command-line)). These first packages were built and tested by GitHub, but few people have run them yet: a word in [GitHub issues](https://github.com/aurelienpierre/sioul/issues) helps.

### The command line

The command line, `sioul`, is in each computer's package, beside the window (`sioul-app`); the Android package has none, so an AI agent connects to Sioul on a computer ([Using an AI agent](ai-agent.md)). Sioul itself runs it from beside its window to train your spam filter by itself. To call it yourself:

| Package | Where `sioul` is, and how to call it |
|---|---|
| Windows installer | `sioul.exe`, beside `sioul-app.exe`, in the folder Sioul was installed in: `%LOCALAPPDATA%\Programs\Sioul` when installed for you alone, as the installer does unless run as an administrator, else `C:\Program Files\Sioul`. It is not added to the `PATH`: give its full path. |
| macOS disk image | `/Applications/Sioul.app/Contents/MacOS/sioul`, once Sioul is in Applications. |
| Flatpak | `flatpak run --command=sioul com.aurelienpierre.Sioul`, followed by what you would type after `sioul`: it runs in the Flatpak's sandbox, with the window's settings and data. |
| AppImage | inside the AppImage. An AI agent needs nothing unpacked: `./Sioul-<version>-x86_64.AppImage mcp` serves it, and [Settings ▸ AI agents](ai-agent.md#connecting) gives the whole command. For the other commands, `./Sioul-<version>-x86_64.AppImage --appimage-extract` unpacks it into a folder `squashfs-root`, where `squashfs-root/usr/bin/sioul` is the command line. |
| Built from the sources | `sioul`, in `~/.local/bin` once installed as [Into your application menu](#into-your-application-menu) says. |
| Android | none. |

These ways of calling it follow from how each package is made; none has been tried by a person yet.

## Resources needed

Measured on a Linux computer with 8 cores, with Sioul and every process it starts counted together (memory as PSS: each shared page counted once), on 6 October 2026, and on 9 October for Sioul alone's memory:

| | Memory | Processor |
|---|---|---|
| **Sioul alone**: an invented profile, no site open, over five minutes | about 80 MB at rest, 190 MB once every page has been opened, in a single process | close to nothing at rest (0.2 % of one core) |
| **Sioul in daily use**: a real mailbox, notes and tasks, and three sites open in real time, over three minutes | about 1.15 GB in all: Sioul's own process 0.4 GB, the pages of the three sites 0.7 GB | under 1 % of one core most of the time (half of the time under 0.4 %), a few seconds at up to 40 % of one core now and then |

- **What is not open costs nothing.** Each page of the window, each form and menu is made the first time you open it, the engine that shows websites starts with the first site you open, and what lists cameras and microphones with the first call. A page not shown for a while is let go, after fifteen minutes on a computer and two on a phone, unless it holds words being typed, an open dialog or a sound playing, and comes back as you left it; the figures of this section were measured before that. On 4 October, before this, Sioul alone took 280 MB, and 1.9 GB in daily use (its own process 0.7 GB).
- **The sites are the heavy part.** The engine that shows them takes about 75 MB in Sioul's own process, once, whatever their number. Each one kept open costs what a tab of a web browser costs, 150 to 350 MB, and the processor its page uses: a chat that keeps itself up to date is the busiest.
- **Disk**: a few megabytes read and written in a few minutes.
- **With the window closed**, the reminder watcher (Settings ▸ Reminders) takes 10 MB and almost no processor.
- **On a phone** (Android, a 2019 phone): about 200 MB while Sioul is on the screen and 140 MB once it is put away, with almost no processor then; each page opens in 0.1 to 0.5 s the first time, and at once after.
- **What to plan for**: 4 GB of memory for Sioul and a few sites beside your other programs, 8 GB to keep many sites open; without sites, Sioul needs very little. Any processor of the last ten years.

### A day beside other apps

Measured on 7 and 8 November 2026, in daily use, with the apps people leave open beside it.

**On a laptop with 8 cores**, Sioul's window open for 17 hours, its processor time over its whole life (`ps`):

| App | Processes | Average load | Resident memory |
|---|---|---|---|
| **Sioul** | 1 | **3.7 % of one core** (under 0.5 % of the processor) | **651 MB** |
| Signal Desktop | 9 | 2.4 % of one core | 1.4 GB |
| VS Code | 27 | 3.4 % of one core | 4.3 GB |
| Chromium | 28 | 5.1 % of one core | 5.2 GB |

Memory is summed over each app's processes; pages they share are counted in each, which favours Sioul's single process a little.

What took Sioul's time at rest was work made again for nothing:
- the Porch made anew each time any mail address checked in, every five minutes each, even with nothing new;
- every event of every calendar read and parsed again several times a minute;
- the shared files looked at every two seconds;
- a site left in view drawn sixty times a second while the window was hidden in the tray;
- and, in the exchange with your other devices every minute, a new encrypted session with the system's keyring, the whole memory of what is shared read and written back, and every shared file hashed again.

Since 10 and 11 November 2026 each is done only when something changed, and nothing is drawn for a hidden window.

### At rest, before and after that work

Measured on 11 November 2026 on the same laptop, with the same real profile: several mail addresses, calendars, contacts, notes, sites kept open, and sharing with a phone. Each version's window was opened, then left alone. Its processes were read every five seconds (`/proc`) for ten minutes, starting two minutes after it opened. The load is in % of one core:

| Version | The window in all | Its own process | Its sites' pages | The reminder watcher |
|---|---|---|---|---|
| 8 November | 2.95 % | about 1.2 % | about 1.8 % | 0.17 % |
| 11 November, morning | 1.24 % | 1.09 % | 0.15 % | 0.03 % |
| **11 November, evening** | **1.1 %** | **0.9 %** | **0.2 %** | **0.05 %** |

- **The sites' pages fell the most.** A site no longer draws while the window is out of sight.
- **The window's own process** varies from minute to minute: from 0.2 % to 1.4 % of one core in the last measure. Before this work, the minute's exchange with the other devices was more than half of it. On invented stand-ins, that exchange now takes 63 ms of the processor where it took 155 ms, and a Porch with nothing new 10 ms where it took about 40.
- **The phone**, the same evening, charging with its screen on, kept in step with the computer every two minutes, its busiest rhythm. Sioul's three processes took 0.8 % of one core, nearly all of it in the background step; its window, put away, took 0.02 %.

A whole day's average, to set beside Signal's in the table above, will be measured again in daily use.

**On a phone** (Android 16, eight efficiency cores, on 5G), 16 hours 20 minutes off its charger, 14 hours 22 minutes of them with the screen off, Android's own estimate (`dumpsys batterystats`):

| App | Battery | Mobile radio kept active |
|---|---|---|
| **Sioul**: mail for several addresses, calendars, contacts, texts and calls, the exchange with the computer | **38 mAh, 0.7 % of the battery** | 53 minutes |
| The system's sync of contacts and calendars | 6 mAh | 14 minutes |
| Proton Mail | 5 mAh | 2 minutes |
| Signal | 4 mAh | 6 minutes |
| The screen | 234 mAh | |

Sioul used the most of the apps on that phone, since it does the work of several, and stayed under 1 % of the battery for the day. Android's estimate leaves the mobile radio out, and Sioul kept it awake longest: its background step woke the phone about every five minutes. Since 10 November 2026, while nothing happens, no other device of yours is in use, no medicine dose comes within the week and the phone does not screen calls, its looks go to ten minutes, then fifteen, each with its mail: four wakes an hour instead of twelve, by the code's count, to be measured again on the phone.

The measure can be made again on any computer: `tools/measure-load.py`, `tools/measure-memory.py` and `tools/measure-idle.py` in the sources ([building.md](https://github.com/aurelienpierre/sioul/blob/main/docs/building.md#measuring-the-load)).

## Or build it from its sources

The rest of this page builds Sioul from its sources: for Linux distributions without packages yet, and to follow the newest changes.

## What it needs

- **Rust** 1.92 or newer, with Cargo.
- **A C++ compiler**: the window is partly written in C++.
- **D-Bus** development files, on Linux: for the system keyring, where passwords go, and for notifications.
- **pcsc-lite** development files, on Linux: for security keys that hold your OpenPGP key.
- **Qt 6.9 or newer** (Sioul is built and used with Qt 6.11), with these modules: Qt Declarative (QML and Qt Quick), Qt WebEngine with Qt WebChannel and Qt PDF, Qt Multimedia, Qt Positioning, Qt Location and Qt Image Formats.

Optional, and installable later:

- **ClamAV**, to have attachments checked before they open. Without it, Sioul tells you a file will not be checked, and asks before opening it.
- **Tesseract and Poppler**, to read the paper letters you scan. Without them, the scans wait, unread. See [Papers and letters](papers.md#paper-letters).

## On Linux

### The packages

=== "Fedora"

    ```
    sudo dnf install git rust cargo gcc-c++ dbus-devel pcsc-lite-devel \
        qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtwebengine-devel \
        qt6-qtwebchannel-devel qt6-qtpdf-devel qt6-qtpositioning-devel \
        qt6-qtmultimedia-devel qt6-qtlocation qt6-qtimageformats
    ```

    Optional: the antivirus, then its signatures, kept up to date:

    ```
    sudo dnf install clamav clamav-update
    sudo freshclam
    sudo systemctl enable --now clamav-freshclam
    ```

    Optional: reading paper letters, in French and English:

    ```
    sudo dnf install tesseract tesseract-langpack-fra poppler-utils
    ```

=== "Debian, Ubuntu, Arch"

    The D-Bus and pcsc-lite development files (Debian and Ubuntu: `libpcsclite-dev`; Arch: `pcsclite`), a C++ compiler, and Qt 6.9 or newer with the modules above, and their QML modules. Distributions name them differently: Debian and Ubuntu as `qt6-…-dev` and `qml6-module-…`, Arch as `qt6-…`. Your release must ship Qt 6.9 or newer.

    Rust from [rustup.rs](https://rustup.rs) when your release's own is older than 1.92.

Sioul is developed on Fedora: other systems have not been tried. If a module is missing, the build stops, or the window does not open and Qt names the missing module in its messages (`QT_FORCE_STDERR_LOGGING=1 sioul-app` shows them in the terminal). A word in [GitHub issues](https://github.com/aurelienpierre/sioul/issues) then helps the next person.

### Building

```
git clone https://github.com/aurelienpierre/sioul.git
cd sioul
cargo build --release -p sioul-cli -p sioul-app
```

It makes `sioul`, the command line, and `sioul-app`, the window, in one go: the libraries they share are compiled once. The first build downloads and compiles a few hundred libraries: it takes a while, and a few gigabytes of disk.

### Into your application menu

```
install -Dm755 target/release/sioul-app ~/.local/bin/sioul-app
install -Dm755 target/release/sioul ~/.local/bin/sioul
install -Dm644 data/com.aurelienpierre.Sioul.desktop ~/.local/share/applications/com.aurelienpierre.Sioul.desktop
install -Dm644 data/com.aurelienpierre.Sioul.metainfo.xml ~/.local/share/metainfo/com.aurelienpierre.Sioul.metainfo.xml
mkdir -p ~/.local/share/icons && cp -r data/icons/hicolor ~/.local/share/icons/
```

Sioul then shows in your application menu as "Sioul". The command line `sioul` is worth installing too, beside `sioul-app`: reminders use it when the window is closed ([Settings](settings.md#reminders)), and your spam filter trains by itself through it.

Install right after building. If you run Sioul's tests (`cargo test`) in between, they leave programs built for testing in `target/release/`, which keep no password: build again before installing. `tools/install.sh` does the builds and the installs in one go, and refuses a program built for testing.

### Updating

In the `sioul` folder: `git pull`, then the `cargo build` line and the lines of [Into your application menu](#into-your-application-menu) again, or `tools/install.sh`. Your settings and data are kept apart from the program, in your own folders: they stay as they are.

## Trying it on invented mail first

From the `sioul` folder, the command line can show the Porch on a few invented messages, without any account:

```
cargo run -q -- --config examples/demo.toml porch
```

## On Windows

Not tried yet. The steps, for those who want to:

1. Rust, through [rustup](https://rustup.rs), with Microsoft's build tools (MSVC).
2. Qt 6.9 or newer from Qt's online installer, for MSVC 2022 64-bit, with the modules above, and Qt's `bin` folder in your `PATH`.
3. `cargo build --release -p sioul-app`.
4. `windeployqt --release --qmldir crates\sioul-app\qml --qmldir crates\sioul-app\qml-desktop target\release\sioul-app.exe` gathers Qt beside the program, the icon in the notification area included. `packaging\windows\sioul.iss` makes an installer with Inno Setup.

On Windows, attachments are checked by Microsoft Defender, through the Antimalware Scan Interface. Reminders come only while the window is open. Tesseract, to read scanned letters, is found where its installer puts it (Program Files, or your own AppData when installed for you alone), even when it is not added to the `PATH`.

## On macOS

Not tried yet. The steps are in [packaging/macos/README.md](https://github.com/aurelienpierre/sioul/blob/main/packaging/macos/README.md): Qt 6.9 or newer from Qt's online installer, Rust from rustup, then `cargo build --release -p sioul-app -p sioul-cli` and a bundle made with `macdeployqt`; the build workflow on GitHub can make the same `.dmg` when started by hand. ClamAV from Homebrew (`brew install clamav`) checks attachments when it is there. The bundle is not signed yet: macOS asks you to confirm the first opening (right click, Open).

## On Android

For 64-bit phones and tablets with Android 9 or later. Sioul is not in a store: its APK, `Sioul-<version>-android-arm64.apk`, is on [the releases page](https://github.com/aurelienpierre/sioul/releases/latest).

1. On the phone or the tablet, open the releases page and download the APK.
2. Open it. Android asks whether your browser (or your file manager) may install apps: allow it, then **Install**. Play Protect, where the phone has it, may say it does not know the app.
3. Each version is signed with the same key, Sioul's: the next one installs over it, your data kept.
4. **Restricted settings**: Android 13 and later keep some settings from an app installed from a file: notification access, and from Android 15 the texts' permissions. The first time Sioul asks for them, Android may answer "Restricted setting"; only then does Sioul's app info offer, under ⋮ (at the top), **Allow restricted settings**, confirmed with your PIN; then ask again in Sioul. Sioul says these steps, in their order, where it asks for them, in the join's result and on the Porch, with **Sioul's app info**. In **Settings ▸ Devices**, this phone's card also has **Android's restricted settings**: the same three steps, a button for each, each ticked once Sioul sees that it worked.

What Sioul then asks for, and what changes in use: [On a phone or a tablet](first-steps.md#on-a-phone). How the APK is built, by GitHub or by hand, and what differs on Android: the [notes on Android](../dev/android.md).

## Next

[Getting started](getting-started.md): the base set up in six steps, and a first calm day with it.

[The window and signing in](first-steps.md): the window and its keys, and signing in at each provider.
