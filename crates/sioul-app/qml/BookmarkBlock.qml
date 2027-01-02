// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A bookmark's own block on its side card (ThingCard.qml, the table's
// `bookmark-captures`; card-unity step 12): its page (its address, Open in
// the browser) or its file (its name, its text), then its captures, newest
// first, each with Read and its menu (Keep this one, Remove, and for a
// capture made in a site's sign-in the agents' switch). Every call goes to
// the bookmarks' own thread (`bookmarksCall`), never the window's; what a
// call changed has the card read again (`changed`). The bookmark's words are
// the person's or a site's, drawn plain.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    property string bookmarkId: ""
    // The card's record (`bookmarks::record_of`): {address, file, captures, file_text, …}.
    property var record: ({})
    // A capture to read as the card opens (the capture bar's « Lire »), once for each time it
    // is asked: the card gives it again at each opening, "" between two.
    property string asked: ""
    // The capture asked that was read already (`asked` is never written here: it follows the card).
    property string answered: ""
    // A capture's text, read in the card: {id, text}; null when none is read.
    property var reading: null
    property string problem: ""
    readonly property bool web: String(block.record.address || "") !== ""
    readonly property var captures: block.record.captures ? Array.from(block.record.captures) : []

    // Something changed: the card reads the bookmark again.
    signal changed
    // Its file, in clear for the desktop's own application (`window.openFile`).
    signal fileOpened(string url)

    // The calls to Rust waiting for their answers, by ticket.
    property var waiting: ({})

    // A call to Rust (`bookmarksCall`); `then(answer)` once answered.
    function call(action, args, then) {
        const ticket = block.sioul.bookmarksCall(action, JSON.stringify(args))
        if (then)
            block.waiting[ticket] = then
    }

    // A capture's text, shown here (« Lire »).
    function read(capture) {
        const id = block.bookmarkId
        block.call("capture-text", { bookmark: id, id: capture }, text => {
            if (id !== block.bookmarkId)
                return
            const answer = JSON.parse(text)
            block.problem = answer.problem
            block.reading = answer.problem === "" ? { id: capture, text: answer.text } : null
        })
    }

    function captureSet(capture, what) {
        const id = block.bookmarkId
        block.call("capture-set", { bookmark: id, id: capture, what: what }, problem => {
            if (id === block.bookmarkId)
                block.problem = problem
            block.changed()
        })
    }

    onBookmarkIdChanged: {
        block.reading = null
        block.problem = ""
    }
    // The capture asked read once the record holds it: as the block is made with both (a card
    // opened by « Lire »), when the record comes after, or when the card asks it again.
    function readAsked() {
        // Read from the record itself: `captures` may not follow it yet as this runs.
        const captures = block.record.captures ? Array.from(block.record.captures) : []
        if (block.asked !== "" && block.asked !== block.answered && captures.some(c => c.id === block.asked)) {
            block.answered = block.asked
            block.read(block.asked)
        }
    }
    onRecordChanged: block.readAsked()
    onAskedChanged: {
        if (block.asked === "")
            block.answered = ""
        else
            block.readAsked()
    }
    Component.onCompleted: block.readAsked()

    spacing: 4

    Label {
        visible: block.problem !== ""
        Layout.fillWidth: true
        text: block.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.warm
    }

    // The page, or the file.
    Label {
        Layout.fillWidth: true
        Layout.topMargin: 6
        text: block.sioul.text(block.web ? "bookmarks-card-page" : "bookmarks-card-file")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.weight: Font.DemiBold
        color: block.theme.text
    }
    // Its address or its file's name: selected and copied (CopyText.qml).
    CopyText {
        objectName: "bookmarkAddress"
        Layout.fillWidth: true
        sioul: block.sioul
        theme: block.theme
        kind: block.web ? "url" : "plain"
        text: String(block.record.address || block.record.file || "")
        wrapMode: TextEdit.WrapAnywhere
    }
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: block.web
        flat: true
        text: block.sioul.text("bookmarks-open-browser")
        onClicked: Qt.openUrlExternally(block.record.address)
    }
    Button {
        objectName: "bookmarkOpenFile"
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: !block.web && String(block.record.file || "") !== ""
        flat: true
        text: block.sioul.text("ui-open")
        onClicked: {
            const id = block.bookmarkId
            block.call("file-open", { id: id }, text => {
                if (id !== block.bookmarkId)
                    return
                const answer = JSON.parse(text)
                block.problem = answer.problem
                if (answer.problem === "")
                    block.fileOpened(answer.url)
            })
        }
    }
    CopyText {
        sioul: block.sioul
        theme: block.theme
        activeFocusOnTab: false
        copyButton: false
        visible: String(block.record.file_text || "") !== ""
        Layout.fillWidth: true
        Layout.maximumHeight: 240
        clip: true
        text: String(block.record.file_text || "")
        wrapMode: TextEdit.Wrap
        color: block.theme.muted
    }

    // Captures, the newest first.
    Label {
        visible: block.web
        Layout.fillWidth: true
        Layout.topMargin: 6
        text: block.sioul.text("bookmarks-card-captures")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.weight: Font.DemiBold
        color: block.theme.text
    }
    Label {
        visible: block.web && block.captures.length === 0
        Layout.fillWidth: true
        text: block.sioul.text("bookmarks-no-capture")
        wrapMode: Text.Wrap
        color: block.theme.muted
    }
    Repeater {
        model: block.web ? block.captures : []

        delegate: ColumnLayout {
            id: captureRow

            required property var modelData

            Layout.fillWidth: true
            spacing: 4

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                CopyText {
                    sioul: block.sioul
                    theme: block.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: captureRow.modelData.line + " · " + captureRow.modelData.ended + (captureRow.modelData.keep ? " · " + block.sioul.text("bookmarks-kept") : "") + (captureRow.modelData.signed !== true && captureRow.modelData.open !== true ? " · " + block.sioul.text("bookmarks-agents-closed") : "")
                    wrapMode: TextEdit.Wrap
                    color: block.theme.text
                }
                Button {
                    objectName: "captureReadCard"
                    visible: captureRow.modelData.pages > 0
                    text: block.sioul.text("bookmarks-read")
                    onClicked: block.read(captureRow.modelData.id)
                }
                Button {
                    objectName: "captureMore"
                    text: "⋮"
                    Accessible.name: block.sioul.text("ui-more")
                    onClicked: captureMenu.popup()

                    SioulMenu {
                        id: captureMenu

                        MenuItem {
                            text: block.sioul.text(captureRow.modelData.keep ? "bookmarks-let-go" : "bookmarks-keep")
                            onTriggered: block.captureSet(captureRow.modelData.id, captureRow.modelData.keep ? "let-go" : "keep")
                        }
                        // Any capture can be kept from agents (Sioul knows a sign-in only by a pinned
                        // site's domain); one made in a pinned site's sign-in has its switch below.
                        MenuItem {
                            visible: captureRow.modelData.signed !== true
                            height: visible ? implicitHeight : 0
                            text: block.sioul.text(captureRow.modelData.open === true ? "bookmarks-agents-close" : "bookmarks-agents-reopen")
                            onTriggered: block.captureSet(captureRow.modelData.id, captureRow.modelData.open === true ? "agents-closed" : "agents-open")
                        }
                        MenuItem {
                            objectName: "captureRemove"
                            text: block.sioul.text("bookmarks-capture-remove")
                            onTriggered: block.captureSet(captureRow.modelData.id, "remove")
                        }
                    }
                }
            }
            // A capture made in a site's sign-in: what agents read of it, and the switch.
            Switch {
                visible: captureRow.modelData.signed === true
                Layout.fillWidth: true
                text: block.theme.plain(block.sioul.textWith("bookmarks-capture-signed", "site", captureRow.modelData.site))
                checked: captureRow.modelData.open === true
                onToggled: block.captureSet(captureRow.modelData.id, checked ? "agents-open" : "agents-closed")
            }
        }
    }
    // The text of the capture asked, tables as Markdown tables.
    TextArea {
        objectName: "captureText"
        visible: block.reading !== null
        Layout.fillWidth: true
        Layout.preferredHeight: 360
        readOnly: true
        wrapMode: TextEdit.NoWrap
        textFormat: TextEdit.PlainText
        font.family: block.theme.mono
        font.pixelSize: 12
        text: block.reading ? block.reading.text : ""
    }

    Connections {
        target: block.sioul
        ignoreUnknownSignals: true

        function onBookmarksAnswered(ticket, answer) {
            const then = block.waiting[ticket]
            if (then === undefined)
                return
            delete block.waiting[ticket]
            then(answer)
        }
    }
}
