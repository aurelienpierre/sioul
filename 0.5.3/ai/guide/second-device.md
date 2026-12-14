
# A second device {#a-second-device}

A first day is lived on one device. When a second one comes (a phone beside a computer, a laptop beside the desk), this page brings it in step. Each device keeps all of its data and works without the others; three things keep them in step, each in its own way.

| What | How it reaches your other devices |
|---|---|
| Mail, contacts, events and tasks | through their own servers, as with any program |
| What Sioul keeps on the device: your settings, your accounts (never their passwords), your hours, who may reach you, the ties between things, drafts, and its own lists (projects, budgets…) | through Sioul's **sharing**: a folder that carries sealed changes |
| Your notes folder | by its own sync app, or through the sharing once you switch it on |

A sync app you already use carries the sharing folder (Nextcloud, Dropbox, Syncthing, Google Drive, OneDrive or another), or Sioul carries it itself when you have a Nextcloud account. Every change is encrypted on your device before it is written there, with a key made from a passphrase you choose: the folder and its server can read nothing. There is no server of ours.

## On the first device: start sharing {#start-sharing}

1. Open **Settings ▸ Sharing**, and find **Between your devices**.
2. **Folder**: choose a folder inside the one your sync app carries, such as a new folder `Sioul` in your Nextcloud folder. With a Nextcloud account in Sioul, you can choose **Sioul keeps it in step with your Nextcloud itself** instead, and need no sync app.
3. **Passphrase**, then **Once more**: a few words you will not forget, at least 12 characters.
4. **Share**.

!!! warning "A lost passphrase cannot be found again"
    It is never sent anywhere, so nobody can recover it for you. If it is lost, stop sharing on every device and start again with a new folder. Nothing on your devices is lost.

## On the new device: join {#join}

Install Sioul and open it ([Install](install.md)). Its Porch offers **Join your other devices**, with three ways in:

- **Sign in to Murena**, or **Sign in to another Nextcloud**: your Nextcloud's own sign-in page opens in your browser, and Sioul then finds your sharing folder there.
- **I use a sync app's folder**: choose the same folder, as your sync app shows it on this device.

Type your passphrase, once, and choose **Join**. A first exchange brings your settings, your accounts and your hours. Passwords never travel: **Still to sign in on this device** lists the accounts that ask for theirs, mail mostly. Give each its password in **Accounts**.

On a computer that shares already, **Add a device**, in the same panel, says what the new device needs.

## What to expect {#what-to-expect}

- **Your rules follow you.** Hours, who may reach you and do-not-disturb set on one device hold on the others, usually within minutes.
- **Each device chooses what travels from it**, part by part, under **What travels from this device** ([What travels from this device](sharing.md#what-travels-from-this-device)).
- **Update your devices together when you can.** Devices on different versions go on sharing, but a part whose form is newer than a device can read waits on that device until it is updated ([Devices on different versions](sharing.md#devices-on-different-versions)).
- **On Android**, a sync app often brings changes only every half hour. Where the folder is on your Nextcloud, Sioul reads your other devices' news there itself: each minute while it is on the screen or another of your devices is in use, and otherwise every few minutes in the background.
- **A phone is not a computer.** What comes on a phone, and what only a computer tells, is in [On a phone or a tablet](first-steps.md#on-a-phone).

More: [Sharing between your devices](sharing.md), which also says what the sharing protects and what it cannot hide.
