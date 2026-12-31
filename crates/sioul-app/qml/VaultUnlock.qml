// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Bitwarden, opened once for the session: by the master password (dropped
// once used), with a second step or a new device's code when asked, or by
// your security key alone. A security key is asked from Bitwarden's own page,
// held unseen in this dialog, which the window gives on computers to every
// dialog, from Sites or from Accounts (SitesWeb.qml, with Qt WebEngine): its
// PIN comes in Sioul's own dialog, above this one. On Android, the steps
// without a key: an app's code, an e-mail's, a YubiKey's, a recovery code.
// Bitwarden's server is asked off the window's thread (sites.rs,
// `bitwarden_later`): the dialog says it waits, and the window stays free
// meanwhile.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: unlock

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Where a security key can be asked: the window's `vaultKeys` (main.qml), a
    // function that gives the component of Bitwarden's page held unseen
    // (SitesWeb.qml's `keyPage`), the web profile made the first time; null on
    // Android, which has no Qt WebEngine, and on a stand-in.
    property var keys: null
    // A security key can be asked here: something to hold Bitwarden's page was given.
    readonly property bool keyCapable: unlock.keys !== null
    // Bitwarden's page, as `keys` gave it once a key was first asked.
    property Component keyComponent: null
    // Bitwarden's page held unseen while a security key is asked, for the window's
    // tests.
    property alias keyView: keyView

    // The vault is open: what asked for it goes on.
    signal unlocked

    // -1: the password only; else the step asked (0 app, 1 e-mail, 3 YubiKey OTP,
    // 7 security key, 8 recovery, 100 new device).
    property int provider: -1
    // The second steps the account offers, by Bitwarden's numbers.
    property var offered: []
    // The security key's step, when the account has one: {page, script}.
    property var key: null
    // The key being asked: {mode: "factor" or "passkey", page, script}; else null.
    property var keyAsk: null
    // The e-mail code was sent for this try.
    property bool sent: false
    // The security key alone opened the vault last time: proposed first.
    property bool passkeyFirst: false
    // What went wrong, in words; "" for nothing.
    property string problem: ""
    // What was done that you should know ("A code was sent…"); "" for nothing.
    property string note: ""
    // The vault's server, named since the master password was last given: said
    // once here, and the next Unlock signs in there (sites.rs, `vault_server`); "" for none.
    property string newServer: ""
    // The steps Sioul can take, in the order Bitwarden's apps propose them:
    // a security key, a YubiKey's code, an app, e-mail; a recovery code only when chosen.
    readonly property var order: [7, 3, 0, 1, 8]
    // Bitwarden's server asked: the ticket waited for (0: none), and what its answer does.
    property int waiting: 0
    // What the answer of the call waited for does, once it comes.
    property var then: null
    // A call to Bitwarden's server is waited for: the buttons wait too.
    readonly property bool busy: unlock.waiting !== 0

    // A call to Bitwarden's server begun (its ticket): `done` takes its answer once it comes.
    function ask(ticket, done) {
        unlock.waiting = ticket
        unlock.then = done
    }

    // The dialog opened afresh: every field and step forgotten, the security key
    // proposed first when it opened the vault last.
    function begin() {
        unlock.waiting = 0
        unlock.then = null
        unlock.provider = -1
        unlock.offered = []
        unlock.key = null
        unlock.keyAsk = null
        unlock.sent = false
        unlock.problem = ""
        unlock.note = ""
        unlock.newServer = ""
        secret.text = ""
        code.text = ""
        unlock.passkeyFirst = unlock.keyCapable && unlock.sioul.viewFlag("bitwarden-passkey")
        unlock.open()
        if (unlock.passkeyFirst)
            passkeyButton.forceActiveFocus()
        else
            secret.forceActiveFocus()
    }

    // The security key alone: no master password.
    function usePasskey() {
        unlock.problem = ""
        unlock.note = ""
        unlock.ask(unlock.sioul.bitwardenPasskeyBegin(), said => {
            const begun = JSON.parse(said)
            if (begun.error)
                unlock.problem = begun.error
            else
                unlock.askKey("passkey", begun)
        })
    }

    // The key asked: Bitwarden's page loaded unseen below, the key asked there
    // at once. A new page each time: each ask is a fresh one.
    function askKey(mode, ask) {
        unlock.problem = ""
        unlock.note = ""
        unlock.keyAsk = null
        if (unlock.keyComponent === null && unlock.keyCapable)
            unlock.keyComponent = unlock.keys()
        Qt.callLater(() => unlock.keyAsk = { mode: mode, page: ask.page, script: ask.script })
    }

    // What the key answered: the vault opened with it, or why not.
    function keyAnswered(mode, result) {
        unlock.keyAsk = null
        const said = JSON.parse(result)
        if (said.error !== undefined)
            unlock.problem = said.error === "not-allowed" ? unlock.sioul.text("bitwarden-key-not-allowed") : unlock.sioul.textWith("bitwarden-key-failed", "error", said.error)
        else if (mode === "passkey")
            unlock.ask(unlock.sioul.bitwardenPasskey(result), opened => unlock.answer(JSON.parse(opened)))
        else
            unlock.ask(unlock.sioul.bitwardenUnlock(secret.text, 7, said.token), opened => unlock.answer(JSON.parse(opened)))
    }

    // A step chosen: e-mail sends its code now, once; the security key is asked at once.
    function choose(provider) {
        unlock.provider = provider
        unlock.problem = ""
        unlock.note = ""
        unlock.keyAsk = null
        if (provider === 1 && !unlock.sent)
            unlock.sendCode()
        if (provider === 7)
            unlock.askKey("factor", unlock.key)
        else
            code.forceActiveFocus()
    }

    // Bitwarden asked to send the code by e-mail.
    function sendCode() {
        unlock.ask(unlock.sioul.bitwardenSendCode(secret.text), problem => {
            unlock.sent = problem === ""
            unlock.note = problem === "" ? unlock.sioul.text("bitwarden-code-sent") : ""
            unlock.problem = problem
        })
    }

    // The vault opened with what was typed: the password, the step chosen and its
    // code.
    function tryIt() {
        if (unlock.busy)
            return
        unlock.keyAsk = null
        unlock.problem = ""
        // The new server named: this Unlock is the person's word for it (101).
        if (unlock.newServer !== "")
            unlock.ask(unlock.sioul.bitwardenUnlock(secret.text, 101, unlock.newServer), opened => unlock.answer(JSON.parse(opened)))
        else
            unlock.ask(unlock.sioul.bitwardenUnlock(secret.text, unlock.provider, code.text), opened => unlock.answer(JSON.parse(opened)))
    }

    // What Bitwarden answered: open, a second step to take, a new device's code, or why not.
    function answer(answer) {
        code.text = ""
        unlock.newServer = answer.server || ""
        if (answer.server) {
            unlock.problem = ""
            secret.forceActiveFocus()
        } else if (answer.ok) {
            secret.text = ""
            unlock.close()
            unlock.unlocked()
        } else if (answer.factor) {
            unlock.key = answer.key || null
            // A security key only where one can be asked (not on Android).
            const can = p => p === 7 ? unlock.key !== null && unlock.keyCapable : [0, 1, 3, 8].indexOf(p) >= 0
            unlock.offered = unlock.order.filter(p => answer.factor.indexOf(p) >= 0 && can(p))
            if (unlock.offered.length === 0) {
                unlock.provider = -1
                // A security key where none can be asked (a phone: every computer's dialog
                // has the window's key page): what to do instead, said.
                const keyElsewhere = answer.factor.indexOf(7) >= 0 && !unlock.keyCapable
                unlock.problem = unlock.sioul.text(keyElsewhere ? "bitwarden-factor-key-phone" : "bitwarden-factor-unsupported")
            } else if (unlock.offered.indexOf(unlock.provider) < 0) {
                unlock.choose(unlock.offered[0])
            } else {
                unlock.problem = unlock.sioul.text("bitwarden-code-refused")
            }
        } else if (answer.new_device) {
            unlock.provider = 100
            unlock.problem = ""
            code.forceActiveFocus()
        } else {
            unlock.problem = answer.error || ""
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(460, (parent ? unlock.roomWidth : 460) - 2 * unlock.theme.gap)
    title: unlock.sioul.text("bitwarden-unlock")
    onClosed: {
        secret.text = ""
        unlock.keyAsk = null
        // An answer still to come opens the vault all the same; this dialog no longer waits for it.
        unlock.waiting = 0
        unlock.then = null
    }

    Connections {
        target: unlock.sioul

        function onBitwardenAnswered(ticket, answer) {
            if (ticket !== unlock.waiting)
                return
            const done = unlock.then
            unlock.waiting = 0
            unlock.then = null
            if (done)
                done(answer)
        }
    }

    header: DialogHead {
        sioul: unlock.sioul
        theme: unlock.theme
        title: unlock.title
        closes: false
    }

    contentItem: ScrollView {
        id: unlockScroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: unlockScroll.availableWidth
            spacing: 8

            Label {
                Layout.fillWidth: true
                text: unlock.sioul.text(unlock.keyCapable ? "bitwarden-unlock-help" : "bitwarden-unlock-help-password")
                wrapMode: Text.Wrap
                color: unlock.theme.text
            }
            // The vault's new server, named once: nothing was sent there yet.
            Label {
                objectName: "newServer"
                visible: unlock.newServer !== ""
                Layout.fillWidth: true
                // A server, or the vault's e-mail when that is what changed.
                text: unlock.newServer === "" ? "" : unlock.newServer.indexOf("@") >= 0 ? unlock.sioul.textWith("bitwarden-new-email", "email", unlock.newServer) : unlock.sioul.textWith("bitwarden-new-server", "server", unlock.newServer)
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: unlock.theme.warm
            }
            // The security key alone, when Bitwarden knows it as a passkey: no master password.
            Button {
                id: passkeyButton

                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: unlock.keyCapable && unlock.provider === -1 && unlock.keyAsk === null
                enabled: !unlock.busy
                highlighted: unlock.passkeyFirst
                text: unlock.sioul.text("bitwarden-passkey")
                icon.name: "security-high"
                onClicked: unlock.usePasskey()
            }
            Label {
                visible: unlock.keyCapable && unlock.provider === -1 && unlock.keyAsk === null
                Layout.fillWidth: true
                text: unlock.sioul.text("bitwarden-passkey-help")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: unlock.theme.muted
            }
            // The key asked: what to do with it, and a way to stop.
            RowLayout {
                visible: unlock.keyAsk !== null
                Layout.fillWidth: true
                spacing: 8

                Icon {
                    iconName: "security-high"
                }
                Label {
                    Layout.fillWidth: true
                    text: unlock.sioul.text(unlock.keyAsk !== null && unlock.keyAsk.mode === "passkey" ? "bitwarden-key-waiting-passkey" : "bitwarden-key-waiting")
                    wrapMode: Text.Wrap
                    color: unlock.theme.text
                }
                Button {
                    flat: true
                    text: unlock.sioul.text("bitwarden-key-stop")
                    onClicked: unlock.keyAsk = null
                }
            }
            // Bitwarden's page that asks the key, held unseen (one point): the key
            // answers there, its PIN in Sioul's own dialog, above this one. The page
            // must be the vault's: Bitwarden takes keys' signatures for its address only.
            Loader {
                id: keyView

                active: unlock.keyAsk !== null && unlock.keyComponent !== null
                visible: active
                Layout.preferredWidth: 1
                Layout.preferredHeight: 1
                sourceComponent: unlock.keyComponent
                // What it asks, then the focus: a page asks a key only while it has it.
                onLoaded: {
                    keyView.item.ask = unlock.keyAsk
                    keyView.item.forceActiveFocus()
                }
            }
            // The key's answer, taken from the page once given; the first call asks the key.
            Timer {
                interval: 300
                repeat: true
                running: unlock.keyAsk !== null && keyView.item !== null
                onTriggered: {
                    const mode = unlock.keyAsk.mode
                    keyView.item.runJavaScript("window.sioulKey ? window.sioulKey() : ''", result => {
                        if (result && unlock.keyAsk !== null && unlock.keyAsk.mode === mode)
                            unlock.keyAnswered(mode, result)
                    })
                }
            }
            Label {
                visible: unlock.provider === -1
                Layout.fillWidth: true
                Layout.topMargin: 6
                text: unlock.sioul.text("bitwarden-password-or")
                wrapMode: Text.Wrap
                color: unlock.theme.text
            }
            PasswordField {
                id: secret

                sioul: unlock.sioul
                Layout.fillWidth: true
                placeholderText: unlock.sioul.text("bitwarden-password")
                onAccepted: unlock.tryIt()
            }
            // The second step, or a new device's code.
            PlainComboBox {
                visible: unlock.offered.length > 1
                Layout.fillWidth: true
                model: unlock.offered.map(p => unlock.sioul.text("bitwarden-factor-" + p))
                currentIndex: Math.max(0, unlock.offered.indexOf(unlock.provider))
                onActivated: index => unlock.choose(unlock.offered[index])
            }
            Label {
                visible: unlock.provider >= 0
                Layout.fillWidth: true
                text: unlock.sioul.text(unlock.provider === 100 ? "bitwarden-new-device" : "bitwarden-code-" + unlock.provider)
                wrapMode: Text.Wrap
                color: unlock.theme.muted
            }
            // No key among the steps the account offers: why a YubiKey may be missing.
            RowLayout {
                visible: unlock.offered.length > 0 && unlock.offered.indexOf(7) < 0 && unlock.offered.indexOf(3) < 0 && unlock.provider !== 100
                Layout.fillWidth: true
                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: unlock.sioul.text("bitwarden-no-key-short")
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: unlock.theme.muted
                }
                ManualButton {
                    sioul: unlock.sioul
                    theme: unlock.theme
                    notes: [{ text: unlock.sioul.text("bitwarden-no-key") }]
                }
            }
            // The security key, asked again (it is asked at once when its step comes).
            Button {
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: unlock.provider === 7 && unlock.keyAsk === null
                highlighted: true
                text: unlock.sioul.text("bitwarden-key-use")
                icon.name: "security-high"
                onClicked: unlock.askKey("factor", unlock.key)
            }
            TextField {
                id: code

                visible: unlock.provider >= 0 && unlock.provider !== 7
                Layout.fillWidth: true
                placeholderText: unlock.sioul.text("bitwarden-code")
                inputMethodHints: Qt.ImhNoPredictiveText
                onAccepted: unlock.tryIt()
            }
            Button {
                visible: unlock.provider === 1
                enabled: !unlock.busy
                flat: true
                text: unlock.sioul.text("bitwarden-code-again")
                onClicked: unlock.sendCode()
            }
            // Bitwarden's server asked: said calmly while it answers.
            Label {
                visible: unlock.busy
                Layout.fillWidth: true
                text: unlock.sioul.text("bitwarden-waiting")
                wrapMode: Text.Wrap
                color: unlock.theme.muted
            }
            Label {
                visible: unlock.note !== ""
                Layout.fillWidth: true
                text: unlock.note
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: unlock.theme.muted
            }
            Label {
                visible: unlock.problem !== ""
                Layout.fillWidth: true
                text: unlock.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: unlock.theme.warm
            }
        }
    }

    footer: DialogFoot {
        sioul: unlock.sioul
        theme: unlock.theme
        mainText: unlock.provider !== 7 ? unlock.sioul.text("bitwarden-open") : ""
        mainEnabled: !unlock.busy
        mainAccent: !unlock.passkeyFirst || unlock.provider >= 0
        onAccepted: unlock.tryIt()
        onRejected: unlock.reject()
    }
}
