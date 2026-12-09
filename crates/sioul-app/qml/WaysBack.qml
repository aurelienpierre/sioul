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
// code made is shown once, with Copy, Save as file… and Print… (a PDF
// written where you choose and opened in your PDF reader, to print from
// there): the field report of 8 December 2026 found no way to copy it but
// the keyboard.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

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

    // The code on the clipboard, by its own field.
    function copyCode() {
        codeText.selectAll()
        codeText.copy()
        codeText.deselect()
        ways.said = ways.sioul.text("ui-copied")
    }

    // The code as a page to print: a PDF where you chose, opened in your PDF reader.
    function printCode(url) {
        const path = ways.theme.localPath(url)
        const escaped = s => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
        const html = "<h2>Sioul</h2><p>" + escaped(ways.sioul.text("store-way-code-file")) + "</p><p style=\"font-family: monospace; font-size: 20pt\">" + escaped(ways.code) + "</p>"
        const failed = pdf.write(html, path)
        if (failed !== "") {
            ways.said = failed
            return
        }
        ways.said = ways.sioul.text("store-way-code-printed")
        Qt.openUrlExternally(ways.theme.fileUrl(path))
    }

    function reread() {
        ways.kept = JSON.parse(ways.sioul.storeWays() || "{}")
    }
    function has(kind) {
        return (ways.kept.ways || []).indexOf(kind) >= 0
    }

    spacing: 10
    Component.onCompleted: ways.reread()

    Label {
        visible: !ways.codeOnly && !ways.passphraseOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-ways-help")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        lineHeight: 1.25
        color: ways.theme.text
    }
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
    Label {
        visible: !ways.codeOnly
        Layout.fillWidth: true
        Layout.topMargin: 6
        text: ways.sioul.text("store-way-passphrase") + (ways.has("passphrase") ? " · " + ways.sioul.text("store-way-kept") : "")
        font.bold: true
        color: ways.theme.text
    }
    Label {
        visible: !ways.codeOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-passphrase-help")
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
    RowLayout {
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
        Button {
            objectName: "storeWayPassphraseKeep"
            enabled: passphrase.text !== ""
            text: ways.sioul.text("store-way-keep")
            onClicked: {
                ways.said = ways.sioul.keepPassphraseWay(passphrase.text, sharing.checked)
                if (ways.said === "")
                    passphrase.text = ""
                ways.reread()
            }
        }
    }
    CheckBox {
        id: sharing

        visible: ways.kept.sharing === true && !ways.codeOnly
        text: ways.sioul.text("store-way-passphrase-sharing")
    }

    // A recovery code.
    Label {
        visible: !ways.passphraseOnly
        Layout.fillWidth: true
        Layout.topMargin: 6
        text: ways.sioul.text("store-way-code") + (ways.has("code") ? " · " + ways.sioul.text("store-way-kept") : "")
        font.bold: true
        color: ways.theme.text
    }
    Label {
        visible: !ways.passphraseOnly && !ways.codeOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-code-help")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: ways.theme.text
    }
    Button {
        objectName: "storeWayCodeMake"
        visible: !ways.passphraseOnly && !(ways.addOnly && ways.has("code") && ways.code === "")
        text: ways.sioul.text("store-way-code-make")
        onClicked: {
            ways.code = ways.sioul.makeRecoveryCode()
            ways.reread()
        }
    }
    Label {
        visible: ways.code !== ""
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-code-shown")
        wrapMode: Text.WordWrap
        color: ways.theme.warm
    }
    // Selectable, with the fields' menu (Copy, Select all) on a right click or a long press.
    TextArea {
        id: codeText

        objectName: "storeWayCode"
        visible: ways.code !== ""
        Layout.fillWidth: true
        readOnly: true
        selectByMouse: true
        text: ways.code
        font.family: "monospace"
        font.pixelSize: 18
        wrapMode: TextEdit.WrapAnywhere
        color: ways.theme.text
    }
    Flow {
        visible: ways.code !== ""
        Layout.fillWidth: true
        spacing: 6

        Button {
            objectName: "storeWayCodeCopy"
            text: ways.sioul.text("store-way-code-copy")
            onClicked: ways.copyCode()
        }
        Button {
            objectName: "storeWayCodeSave"
            text: ways.sioul.text("store-way-code-save")
            onClicked: saveDialog.open()
        }
        Button {
            objectName: "storeWayCodePrint"
            text: ways.sioul.text("store-way-code-print")
            onClicked: printDialog.open()
        }
    }
    FileDialog {
        id: saveDialog

        fileMode: FileDialog.SaveFile
        defaultSuffix: "txt"
        nameFilters: ["*.txt"]
        onAccepted: ways.said = ways.sioul.saveRecoveryCode(saveDialog.selectedFile.toString(), ways.code)
    }
    FileDialog {
        id: printDialog

        fileMode: FileDialog.SaveFile
        defaultSuffix: "pdf"
        nameFilters: ["*.pdf"]
        onAccepted: ways.printCode(printDialog.selectedFile.toString())
    }
    PdfWriter {
        id: pdf
    }

    // A security key.
    Label {
        visible: !ways.codeOnly && !ways.passphraseOnly
        Layout.fillWidth: true
        Layout.topMargin: 6
        text: ways.sioul.text("store-way-card") + (ways.has("card") ? " · " + ways.sioul.text("store-way-kept") : "")
        font.bold: true
        color: ways.theme.text
    }
    Label {
        visible: !ways.codeOnly && !ways.passphraseOnly
        Layout.fillWidth: true
        text: ways.sioul.text("store-way-card-help")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: ways.theme.text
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
