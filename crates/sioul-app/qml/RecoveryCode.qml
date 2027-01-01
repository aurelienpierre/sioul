// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A recovery code, shown once (docs/store.md, "Ways back"), with Copy, Save as file… and
// Print… (a page as a PDF where you choose, to print from there), then two of its groups asked
// back from your own copy, one in its midst and the last: a code cut short, or copied with a
// group missing, is found out now and not on the day it is needed. A file is said written only
// once Sioul has read it back whole, and then nothing is asked back. In Settings ▸ Sealing
// (StorePage.qml) and at a computer's first sealing (WaysBack.qml); whoever shows it lets the
// sealing go on, or the code before stop, only once it is `proven`. On a phone, Copy marks it
// sensitive and the window is kept from captures while it shows (Secrets.java).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

ColumnLayout {
    id: shown

    // The backend, or the object of the screen before the window (storegate.rs): `text`,
    // `textCounted`, `codeGroupIs`, and where it is written (`write`).
    required property var sioul
    required property var theme
    // The code, its groups joined by dashes; "" for none.
    property string code: ""
    // Its groups asked back; off where nothing waits for it any more.
    property bool asks: true
    // What the last press said.
    property string said: ""
    // Written where you chose, and read back whole.
    property bool written: false
    // Known to be kept whole: read back from a file, or its two groups from your copy.
    readonly property bool proven: shown.code !== "" && (!shown.asks || shown.written || (midst.matches && last.matches))

    readonly property var groups: shown.code === "" ? [] : shown.code.split("-")
    // The group asked back besides the last, from 0; another for each code.
    property int asked: 0
    // The code as it is read: a line ends between two groups, never inside one.
    readonly property string words: shown.groups.join("- ")

    onCodeChanged: {
        const count = shown.code.split("-").length
        shown.asked = count > 2 ? 1 + Math.floor(Math.random() * (count - 2)) : 0
        shown.said = ""
        shown.written = false
        midst.text = ""
        last.text = ""
    }

    // While it shows, a phone's window is kept from captures and from the recent apps' picture.
    property bool kept: false
    function keep(on) {
        if (shown.kept === on || typeof shown.sioul.secretShown !== "function")
            return
        shown.kept = on
        shown.sioul.secretShown(on)
    }
    onVisibleChanged: shown.keep(shown.visible)
    Component.onCompleted: shown.keep(shown.visible)
    Component.onDestruction: shown.keep(false)

    // The code written where a dialog said, as a text or as a page (`pdf`, base64), off the
    // window's thread; `then` once it was read back there.
    function write(url, pdf, then) {
        const code = shown.code
        shown.said = ""
        // Written over the same file, the copy before is no more.
        shown.written = false
        acts.act("store-code-save", { url: String(url), code: code, pdf: pdf }, () => shown.sioul.saveRecoveryCode(String(url), code, pdf), answer => {
            // Another code was made meanwhile: that file holds the one before.
            if (shown.code !== code)
                return
            shown.said = answer.said || shown.sioul.text("store-way-code-not-saved")
            // Two writings at once: the last answer says it.
            shown.written = answer.ok === true
            if (!shown.written)
                return
            if (then)
                then()
        })
    }
    function save(url) {
        shown.write(url, "", null)
    }
    // As a page: opened in your PDF reader, except on a phone, whose words say where it is.
    function printed(url) {
        // Each size in points: without one, the window's font, in pixels, comes out 3 to 4 points high on paper.
        const escaped = s => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
        const html = "<p style=\"font-size: 18pt; font-weight: 600\">Sioul</p><p style=\"font-size: 12pt\">" + escaped(shown.sioul.text("store-way-code-file")) + "</p><p style=\"font-family: monospace; font-size: 20pt\">" + escaped(shown.words) + "</p>"
        // No page made ("?"): refused there, with its reason.
        shown.write(url, pdf.page(html, "Sioul") || "?", () => {
            if (/^file:/.test(String(url)))
                Qt.openUrlExternally(url)
        })
    }

    // The code, or what is selected of it, copied; on a phone marked sensitive (Secrets.java).
    function copied(words) {
        if (typeof shown.sioul.copySecret !== "function" || !shown.sioul.copySecret(words)) {
            plain.text = words
            plain.selectAll()
            plain.copy()
            plain.text = ""
        }
        shown.said = shown.sioul.text("ui-copied")
    }

    readonly property ActsOff acts: ActsOff {
        sioul: shown.sioul
    }

    spacing: 6
    visible: shown.code !== ""

    Label {
        Layout.fillWidth: true
        text: shown.sioul.text("store-way-code-shown")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: shown.theme.warm
    }
    // Selectable, with the fields' menu (Copy, Select all) on a right click or a long press.
    TextArea {
        id: codeText

        objectName: "storeCodeText"
        Layout.fillWidth: true
        readOnly: true
        selectByMouse: true
        text: shown.words
        font.family: "monospace"
        font.pixelSize: 18
        wrapMode: TextEdit.WordWrap
        color: shown.theme.text
        // The menu's Copy and the keyboard's: what is selected, marked sensitive as the button marks it.
        function copyHere() {
            shown.copied(codeText.selectedText.replace(/ /g, ""))
        }
        Keys.onPressed: event => {
            if (event.matches(StandardKey.Copy) && codeText.selectedText !== "") {
                codeText.copyHere()
                event.accepted = true
            }
        }
    }
    // What Copy takes: the code alone, without the spaces that part its lines.
    TextEdit {
        id: plain

        visible: false
    }
    Flow {
        Layout.fillWidth: true
        spacing: 6

        WrapButton {
            objectName: "storeCodeCopy"
            width: Math.min(implicitWidth, parent.width)
            text: shown.sioul.text("store-way-code-copy")
            onClicked: shown.copied(shown.code)
        }
        WrapButton {
            objectName: "storeCodeSave"
            width: Math.min(implicitWidth, parent.width)
            text: shown.sioul.text("store-way-code-save")
            onClicked: saveDialog.open()
        }
        WrapButton {
            objectName: "storeCodePrint"
            width: Math.min(implicitWidth, parent.width)
            text: shown.sioul.text("store-way-code-print")
            onClicked: printDialog.open()
        }
    }
    Label {
        objectName: "storeCodeSaid"
        visible: shown.said !== ""
        Layout.fillWidth: true
        text: shown.said
        textFormat: Text.PlainText
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        color: shown.theme.text
    }

    // Two groups, read from your copy.
    Label {
        objectName: "storeCodeProve"
        visible: shown.asks
        Layout.fillWidth: true
        Layout.topMargin: 6
        text: shown.sioul.text(shown.written ? "store-code-proven-file" : shown.proven ? "store-code-proven" : "store-code-prove")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: shown.theme.text
    }
    RowLayout {
        visible: shown.asks && !shown.written
        Layout.fillWidth: true
        spacing: 8

        CodeGroup {
            id: midst

            objectName: "storeCodeMidst"
            name: shown.sioul.textCounted("store-code-prove-group", shown.asked + 1)
            group: shown.asked
        }
        CodeGroup {
            id: last

            objectName: "storeCodeLast"
            name: shown.sioul.textCounted("store-code-prove-last", shown.groups.length)
            group: shown.groups.length - 1
        }
    }
    Label {
        objectName: "storeCodeProveNot"
        visible: shown.asks && !shown.written && (midst.wrong || last.wrong)
        Layout.fillWidth: true
        text: shown.sioul.text("store-code-prove-not")
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: shown.theme.warm
    }

    // One group typed back, under its name.
    component CodeGroup: ColumnLayout {
        id: asking

        property string name: ""
        property int group: 0
        property alias text: field.text
        readonly property bool matches: shown.code !== "" && shown.sioul.codeGroupIs(shown.code, asking.group, field.text)
        // As long as a group, and not this one.
        readonly property bool wrong: !asking.matches && field.text.trim().length >= 4

        Layout.fillWidth: true
        // Both alike, whatever their names' length.
        Layout.preferredWidth: 1
        Layout.alignment: Qt.AlignBottom
        spacing: 2

        Label {
            Layout.fillWidth: true
            text: asking.name
            textFormat: Text.PlainText
            wrapMode: Text.WordWrap
            color: shown.theme.text
        }
        TextField {
            id: field

            Layout.fillWidth: true
            font.family: "monospace"
            font.pixelSize: 18
            inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
            Accessible.name: asking.name
        }
    }

    FileDialog {
        id: saveDialog

        fileMode: FileDialog.SaveFile
        defaultSuffix: "txt"
        nameFilters: ["*.txt"]
        onAccepted: shown.save(saveDialog.selectedFile)
    }
    FileDialog {
        id: printDialog

        fileMode: FileDialog.SaveFile
        defaultSuffix: "pdf"
        nameFilters: ["*.pdf"]
        onAccepted: shown.printed(printDialog.selectedFile)
    }
    PdfWriter {
        id: pdf
    }
}
