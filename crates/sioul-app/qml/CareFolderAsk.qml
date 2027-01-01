// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Asked once, when an invoice marked for health is printed while where such
// invoices go is not said yet (`invoice.care_folder`; docs/clients.md, "What
// protects"): such a PDF names the person, so nothing was copied. One
// sentence, then three answers, one press each: a folder of yours (the
// system's chooser, Sioul's own on Android), the invoices' folder as the
// others, or nowhere (shown from Sioul alone). The answer is the setting,
// written by the settings' writer and changed later in Settings ▸ Invoices;
// once it is written, `answered` lets the page print the invoice again. The
// ✕, Escape or a phone's Back leave it unsaid: nothing is copied, and it is
// asked again at the next print.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

SafeDialog {
    id: ask

    // Sioul's backend (backend.rs): its words in your language, and the setting it writes.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // It keeps the key of what it was opened for: TypingEnds.qml leaves it open.
    readonly property bool keepsItsThing: true
    // The invoice that was printed, printed again once the answer is written.
    property string number: ""
    // The answer sent to the settings' writer, until it says it is written; null: none waits.
    property var asked: null
    // What went wrong writing it, said under the answers.
    property string problem: ""

    // The answer is written: the page prints `number` again.
    signal answered(string number)

    function begin(number) {
        ask.number = number
        ask.asked = null
        ask.problem = ""
        ask.open()
    }

    // One answer: a folder's path, "same" or "none", written by the settings' writer.
    function take(value) {
        ask.asked = value
        ask.problem = ask.sioul.setSetting("invoice.care_folder", JSON.stringify(value))
        if (ask.problem !== "")
            ask.asked = null
    }

    // A folder of yours: the system's chooser, or on Android Sioul's own (the system's refuses the phone's storage).
    function choose() {
        if (Qt.platform.os !== "android") {
            chooser.open()
            return
        }
        if (browser.item === null) {
            browser.setSource("FolderBrowser.qml", { sioul: ask.sioul, theme: ask.theme })
        }
        const own = browser.item as FolderBrowser
        if (own !== null) {
            own.begin("")
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(440, (parent ? ask.roomWidth : 440) - 2 * ask.theme.gap)
    title: ask.sioul.text("invoice-care-ask-title")

    header: DialogHead {
        sioul: ask.sioul
        theme: ask.theme
        title: ask.title
        onCloseAsked: ask.close()
    }

    contentItem: ColumnLayout {
        spacing: ask.theme.labelGap

        Label {
            Layout.fillWidth: true
            text: ask.sioul.text("invoice-care-ask")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: ask.theme.text
        }
        Button {
            objectName: "careFolderYours"
            Layout.fillWidth: true
            enabled: ask.asked === null
            text: ask.sioul.text("set-folder-yours")
            onClicked: ask.choose()
        }
        Button {
            objectName: "careFolderSame"
            Layout.fillWidth: true
            enabled: ask.asked === null
            text: ask.sioul.text("set-invoice-care-folder-same")
            onClicked: ask.take("same")
        }
        Button {
            objectName: "careFolderNone"
            Layout.fillWidth: true
            enabled: ask.asked === null
            text: ask.sioul.text("set-invoice-care-folder-none")
            onClicked: ask.take("none")
        }
        Label {
            objectName: "careFolderProblem"
            visible: ask.problem !== ""
            Layout.fillWidth: true
            text: ask.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: ask.theme.warm
        }
    }

    Connections {
        target: ask.sioul
        ignoreUnknownSignals: true

        function onSettingWritten(key, problem) {
            if (key !== "invoice.care_folder" || ask.asked === null)
                return
            ask.asked = null
            ask.problem = problem
            if (problem === "") {
                ask.close()
                ask.answered(ask.number)
            }
        }
    }

    FolderDialog {
        id: chooser

        // On Windows the address is file:///C:/…: its path is C:/…; on Android, a folder of the phone's storage.
        onAccepted: {
            const path = ask.theme.localPath(selectedFolder)
            if (path === "")
                ask.problem = ask.sioul.text("folder-not-on-device")
            else
                ask.take(path)
        }
    }
    // On Android: Sioul's own folder browser, made the first time (a dialog over the window:
    // this holder itself takes no room).
    Loader {
        id: browser

        visible: false
    }
    Connections {
        target: browser.item

        function onChosen(path) {
            ask.take(path)
        }
    }
}
