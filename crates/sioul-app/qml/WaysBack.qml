// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The ways back to what Sioul keeps on this device (docs/store.md, "Ways
// back"): a passphrase, a recovery code, the person's security key, each
// with what it protects against, each an option, none needed. With none
// kept, what a lost keyring entry would cost, said plainly. Shown once at the
// first sealing (StoreGateWindow.qml; Settings ▸ Sealing, StorePage.qml, has
// its own cards for the ways back); `sioul` is the screen's object, which
// answers `storeWays`, `keepPassphraseWay`, `makeRecoveryCode`,
// `saveRecoveryCode`, `keepCardWay`, `forgetWay` and `text`. A recovery
// code made is shown once, and two of its groups asked back at the first
// sealing (RecoveryCode.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: ways

    required property var sioul
    required property var theme
    // What is kept, read again after each change (`storeWays`).
    property var kept: ({ ways: [], sharing: false })
    // A recovery code just made: shown once, here.
    property string code: ""
    // What the last press said ("" when done quietly).
    property string said: ""
    // Only the recovery code's part: the first sealing's step 1 (StoreGateWindow.qml).
    property bool codeOnly: false
    // Only the passphrase's part: the first sealing's step 2.
    property bool passphraseOnly: false
    // Only adding what is not kept yet: after the first sealing (its stage "offer"), a way kept
    // is changed or taken out in Settings ▸ Sealing, with a proof (review of store-settings).
    property bool addOnly: false

    // The code shown is known to be kept whole (RecoveryCode.qml).
    readonly property bool proven: codeShown.proven
    // Nothing half typed: no passphrase, or the same one twice.
    readonly property bool settled: passphrase.text === again.text

    // The passphrase typed, if any, kept as a way back: false, with the reason said, when it is not.
    function keepTyped() {
        if (passphrase.text === "" && again.text === "")
            return true
        if (!ways.settled) {
            ways.said = ways.sioul.text("store-passphrase-mismatch")
            return false
        }
        ways.said = ways.sioul.keepPassphraseWay(passphrase.text, sharing.checked)
        const kept = ways.said === ""
        if (kept) {
            passphrase.text = ""
            again.text = ""
        }
        ways.reread()
        return kept
    }
    function reread() {
        ways.kept = JSON.parse(ways.sioul.storeWays() || "{}")
    }
    function has(kind) {
        return (ways.kept.ways || []).indexOf(kind) >= 0
    }

    spacing: 10
    Component.onCompleted: ways.reread()

    // None kept: what a lost keyring entry would cost, plainly.
    Label {
        objectName: "storeWaysNone"
        visible: (ways.kept.ways || []).length === 0 && !ways.codeOnly && !ways.passphraseOnly
        Layout.fillWidth: true
        text: ways.sioul.text(ways.kept.sharing ? "store-ways-none" : "store-ways-none-alone")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        lineHeight: 1.25
        color: ways.theme.warm
    }

    // A passphrase.
    ManualHeading {
        visible: !ways.codeOnly
        Layout.topMargin: 6
        sioul: ways.sioul
        theme: ways.theme
        text: ways.sioul.text("store-way-passphrase") + (ways.has("passphrase") ? " · " + ways.sioul.text("store-way-kept") : "")
        minor: true
        notes: [
            { text: ways.sioul.text("store-ways-help") },
            { text: ways.sioul.text("store-way-passphrase-help") }
        ]
    }
    Label {
        visible: !ways.codeOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-passphrase-help-short")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: ways.theme.text
    }
    // Which one it is: a passphrase way stays the one it was kept with.
    Label {
        objectName: "storeWayPassphraseKept"
        visible: (ways.kept.passphrase || "") !== "" && !ways.codeOnly
        Layout.fillWidth: true
        text: ways.kept.passphrase || ""
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: ways.theme.text
    }
    ColumnLayout {
        objectName: "storeWayPassphraseFields"
        visible: !ways.codeOnly && !(ways.addOnly && ways.has("passphrase"))
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: passphrase

            objectName: "storeWayPassphrase"
            Layout.fillWidth: true
            echoMode: TextInput.Password
            placeholderText: ways.sioul.text("store-way-passphrase")
        }
        // Twice: a slip in one typed once would be found out only the day it is needed.
        TextField {
            id: again

            objectName: "storeWayPassphraseAgain"
            Layout.fillWidth: true
            echoMode: TextInput.Password
            placeholderText: ways.sioul.text("store-way-passphrase-again")
        }
        Label {
            objectName: "storeWayPassphraseMismatch"
            visible: again.text !== "" && !ways.settled
            Layout.fillWidth: true
            text: ways.sioul.text("store-passphrase-mismatch")
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: ways.theme.warm
        }
        Button {
            objectName: "storeWayPassphraseKeep"
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            enabled: passphrase.text !== "" && ways.settled
            text: ways.sioul.text("store-way-keep")
            onClicked: ways.keepTyped()
        }
    }
    WrapCheckBox {
        id: sharing

        visible: ways.kept.sharing === true && !ways.codeOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-passphrase-sharing")
    }

    // A recovery code.
    ManualHeading {
        visible: !ways.passphraseOnly
        Layout.topMargin: 6
        sioul: ways.sioul
        theme: ways.theme
        text: ways.sioul.text("store-way-code") + (ways.has("code") ? " · " + ways.sioul.text("store-way-kept") : "")
        minor: true
        notes: [{ text: ways.sioul.text("store-way-code-help") }]
    }
    Label {
        visible: !ways.passphraseOnly && !ways.codeOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-code-help-short")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: ways.theme.text
    }
    Button {
        objectName: "storeWayCodeMake"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: !ways.passphraseOnly && !(ways.addOnly && ways.has("code") && ways.code === "")
        text: ways.sioul.text("store-way-code-make")
        onClicked: {
            ways.code = ways.sioul.makeRecoveryCode()
            ways.reread()
        }
    }
    RecoveryCode {
        id: codeShown

        Layout.fillWidth: true
        sioul: ways.sioul
        theme: ways.theme
        code: ways.code
        // Asked back at the first sealing, which waits for it; made after, it opens already.
        asks: ways.codeOnly
    }

    // A security key.
    ManualHeading {
        visible: !ways.codeOnly && !ways.passphraseOnly
        Layout.topMargin: 6
        sioul: ways.sioul
        theme: ways.theme
        text: ways.sioul.text("store-way-card") + (ways.has("card") ? " · " + ways.sioul.text("store-way-kept") : "")
        minor: true
        notes: [{ text: ways.sioul.text("store-way-card-help") }]
    }
    // Reset, or given a new encryption key since: its way opens nothing now.
    Label {
        objectName: "storeWayCardStale"
        visible: (ways.kept.stale || []).length > 0 && !ways.codeOnly && !ways.passphraseOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-card-stale")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: ways.theme.warm
    }
    Button {
        objectName: "storeWayCardKeep"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: !ways.codeOnly && !ways.passphraseOnly
        text: ways.sioul.text("store-way-keep")
        onClicked: {
            ways.said = ways.sioul.keepCardWay()
            ways.reread()
        }
    }

    // Each kept: taken out again, on its own.
    Flow {
        objectName: "storeWaysForget"
        visible: (ways.kept.ways || []).length > 0 && !ways.codeOnly && !ways.passphraseOnly && !ways.addOnly
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: ways.kept.ways || []

            Button {
                required property var modelData

                text: ways.sioul.text("store-way-forget") + " · " + ways.sioul.text("store-way-" + modelData)
                onClicked: {
                    ways.said = ways.sioul.forgetWay(modelData)
                    ways.reread()
                }
            }
        }
    }
    Label {
        objectName: "storeWaysSaid"
        visible: ways.said !== ""
        Layout.fillWidth: true
        text: ways.said
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: ways.theme.text
    }
}
