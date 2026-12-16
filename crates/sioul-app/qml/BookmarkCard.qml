// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A bookmark's card (docs/bookmarks.md, "A bookmark's card"), modal, its
// sections headed, the most useful first: The page (its address, Open in
// Sioul's view) or The file (its name, its text); Captures (newest first,
// each with Read and its menu: Keep this one, Remove, and for a capture made
// in a site's sign-in the agents' switch); Folder and categories, changed in
// place; Note; Ties (a flat list). The bookmark's words are the person's or
// a site's, drawn plain.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: card

    required property var sioul
    required property var theme
    // The folders in use, to choose one.
    property var folders: []
    property string bookmarkId: ""
    // Its card as Rust gives it (`bookmarks::card`).
    property var shown: null
    property string problem: ""
    // A capture's text, read in the card: {id, text}; null when none is read.
    property var reading: null

    // Something changed: the page reads the bookmarks again.
    signal saved
    // Open the bookmark's page in Sioul's view.
    signal openAsked(string id)

    // The calls to Rust waiting for their answers, by ticket: each made on
    // the bookmarks' own thread, never the window's (review of the bookmarks, B1).
    property var waiting: ({})

    // A call to Rust (`bookmarksCall`); `then(answer)` once answered.
    function call(action, args, then) {
        const ticket = card.sioul.bookmarksCall(action, JSON.stringify(args))
        if (then)
            card.waiting[ticket] = then
    }

    function show(id) {
        // A field being written is left first, saved to the one it was written for: never to the next one.
        const writing = card.contentItem.Window.activeFocusItem
        let inside = writing
        while (inside && inside !== card.contentItem)
            inside = inside.parent
        if (inside && writing.editingFinished !== undefined)
            writing.focus = false
        card.bookmarkId = id
        card.reading = null
        card.reload()
        card.open()
    }

    function reload() {
        const id = card.bookmarkId
        card.call("card", { id: id }, answer => {
            if (id !== card.bookmarkId)
                return
            card.shown = JSON.parse(answer)
            card.problem = card.shown.problem || ""
            if (card.shown.bookmark) {
                titleField.text = card.shown.bookmark.title
                folderField.text = card.shown.bookmark.folder
                categoriesField.text = card.shown.bookmark.categories.join(", ")
                noteField.text = card.shown.bookmark.note
            }
        })
    }

    function change(field, value) {
        const asked = {}
        asked[field] = value
        card.call("change", { id: card.bookmarkId, asked: JSON.stringify(asked) }, problem => {
            card.problem = problem
            if (problem === "") {
                card.reload()
                card.saved()
            }
        })
    }

    // A capture's text, shown in the card ("Read").
    function read(capture) {
        card.call("capture-text", { bookmark: card.bookmarkId, id: capture }, text => {
            const answer = JSON.parse(text)
            card.problem = answer.problem
            card.reading = answer.problem === "" ? { id: capture, text: answer.text } : null
        })
    }

    function captureSet(capture, what) {
        card.call("capture-set", { bookmark: card.bookmarkId, id: capture, what: what }, problem => {
            card.problem = problem
            card.reload()
            card.saved()
        })
    }

    readonly property var mark: card.shown && card.shown.bookmark ? card.shown.bookmark : null

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(card.reading ? 900 : 600, (parent ? card.roomWidth : 600) - 2 * card.theme.gap)
    height: Math.min(implicitHeight, (parent ? card.roomHeight : 800) - 2 * card.theme.gap)
    title: card.theme.plain(card.mark ? card.mark.title : "")
    // Its title, and the card's ✕ at the top right: the foot keeps Remove alone.
    header: DialogHead {
        sioul: card.sioul
        theme: card.theme
        title: card.title
        onCloseAsked: card.close()
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 14

            CopyText {
                sioul: card.sioul
                theme: card.theme
                activeFocusOnTab: false
                copyButton: false
                visible: card.problem !== ""
                Layout.fillWidth: true
                text: card.problem
                wrapMode: TextEdit.Wrap
                color: card.theme.warm
            }

            // The page, or the file.
            Section {
                theme: card.theme
                title: card.sioul.text(card.mark && card.mark.file ? "bookmarks-card-file" : "bookmarks-card-page")
                Layout.fillWidth: true

                // Its address or its file's name: selected and copied (CopyText.qml).
                CopyText {
                    objectName: "bookmarkAddress"
                    Layout.fillWidth: true
                    sioul: card.sioul
                    theme: card.theme
                    kind: card.mark && (card.mark.address || "") !== "" ? "url" : "plain"
                    text: card.mark ? (card.mark.address || card.mark.file || "") : ""
                    wrapMode: TextEdit.WrapAnywhere
                }
                RowLayout {
                    visible: card.mark !== null && (card.mark.address || "") !== ""
                    spacing: 8

                    Button {
                        objectName: "bookmarkOpen"
                        text: card.sioul.text("bookmarks-open")
                        onClicked: {
                            card.close()
                            card.openAsked(card.bookmarkId)
                        }
                    }
                    Button {
                        flat: true
                        text: card.sioul.text("bookmarks-open-browser")
                        onClicked: Qt.openUrlExternally(card.mark.address)
                    }
                }
                CopyText {
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: card.shown !== null && (card.shown.file_text || "") !== ""
                    Layout.fillWidth: true
                    Layout.maximumHeight: 240
                    clip: true
                    text: card.shown ? (card.shown.file_text || "") : ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.muted
                }
            }

            // Captures, the newest first.
            Section {
                visible: card.mark !== null && (card.mark.address || "") !== ""
                theme: card.theme
                title: card.sioul.text("bookmarks-card-captures")
                Layout.fillWidth: true

                Label {
                    visible: card.shown !== null && (card.shown.captures || []).length === 0
                    Layout.fillWidth: true
                    text: card.sioul.text("bookmarks-no-capture")
                    wrapMode: Text.Wrap
                    color: card.theme.muted
                }
                Repeater {
                    model: card.shown ? (card.shown.captures || []) : []

                    delegate: ColumnLayout {
                        id: captureRow

                        required property var modelData

                        Layout.fillWidth: true
                        spacing: 4

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            CopyText {
                                sioul: card.sioul
                                theme: card.theme
                                activeFocusOnTab: false
                                copyButton: false
                                Layout.fillWidth: true
                                text: captureRow.modelData.line + " · " + captureRow.modelData.ended + (captureRow.modelData.keep ? " · " + card.sioul.text("bookmarks-kept") : "") + (captureRow.modelData.signed !== true && captureRow.modelData.open !== true ? " · " + card.sioul.text("bookmarks-agents-closed") : "")
                                wrapMode: TextEdit.Wrap
                                color: card.theme.text
                            }
                            Button {
                                objectName: "captureReadCard"
                                visible: captureRow.modelData.pages > 0
                                text: card.sioul.text("bookmarks-read")
                                onClicked: card.read(captureRow.modelData.id)
                            }
                            Button {
                                text: "⋮"
                                Accessible.name: card.sioul.text("ui-more")
                                onClicked: captureMenu.popup()

                                Menu {
                                    id: captureMenu

                                    MenuItem {
                                        text: card.sioul.text(captureRow.modelData.keep ? "bookmarks-let-go" : "bookmarks-keep")
                                        onTriggered: card.captureSet(captureRow.modelData.id, captureRow.modelData.keep ? "let-go" : "keep")
                                    }
                                    // Any capture can be kept from agents (Sioul knows a sign-in only by a pinned
                                    // site's domain); one made in a pinned site's sign-in has its switch below.
                                    MenuItem {
                                        visible: captureRow.modelData.signed !== true
                                        height: visible ? implicitHeight : 0
                                        text: card.sioul.text(captureRow.modelData.open === true ? "bookmarks-agents-close" : "bookmarks-agents-reopen")
                                        onTriggered: card.captureSet(captureRow.modelData.id, captureRow.modelData.open === true ? "agents-closed" : "agents-open")
                                    }
                                    MenuItem {
                                        text: card.sioul.text("bookmarks-capture-remove")
                                        onTriggered: card.captureSet(captureRow.modelData.id, "remove")
                                    }
                                }
                            }
                        }
                        // A capture made in a site's sign-in: what agents read of it, and the switch.
                        Switch {
                            visible: captureRow.modelData.signed === true
                            text: card.theme.plain(card.sioul.textWith("bookmarks-capture-signed", "site", captureRow.modelData.site))
                            checked: captureRow.modelData.open === true
                            onToggled: card.captureSet(captureRow.modelData.id, checked ? "agents-open" : "agents-closed")
                        }
                    }
                }
                // The text of the capture asked, tables as Markdown tables.
                TextArea {
                    objectName: "captureText"
                    visible: card.reading !== null
                    Layout.fillWidth: true
                    Layout.preferredHeight: 360
                    readOnly: true
                    wrapMode: TextEdit.NoWrap
                    textFormat: TextEdit.PlainText
                    font.family: card.theme.mono
                    font.pixelSize: 12
                    text: card.reading ? card.reading.text : ""
                }
            }

            // Its title, folder and categories, changed in place.
            Section {
                theme: card.theme
                title: card.sioul.text("bookmarks-card-filed")
                Layout.fillWidth: true

                GridLayout {
                    Layout.fillWidth: true
                    columns: card.width < 420 ? 1 : 2
                    columnSpacing: 10
                    rowSpacing: 6

                    Label {
                        text: card.sioul.text("bookmarks-field-title")
                        color: card.theme.muted
                    }
                    TextField {
                        id: titleField

                        Layout.fillWidth: true
                        onEditingFinished: if (card.mark && titleField.text.trim() !== "" && titleField.text !== card.mark.title) card.change("title", titleField.text)
                    }
                    Label {
                        text: card.sioul.text("bookmarks-field-folder")
                        color: card.theme.muted
                    }
                    TextField {
                        id: folderField

                        Layout.fillWidth: true
                        placeholderText: card.sioul.text("bookmarks-field-folder-hint")
                        onEditingFinished: if (card.mark && folderField.text !== card.mark.folder) card.change("folder", folderField.text)
                    }
                    Label {
                        text: card.sioul.text("bookmarks-field-categories")
                        color: card.theme.muted
                    }
                    TextField {
                        id: categoriesField

                        Layout.fillWidth: true
                        placeholderText: card.sioul.text("bookmarks-field-categories-hint")
                        onEditingFinished: if (card.mark && categoriesField.text !== card.mark.categories.join(", ")) card.change("categories", categoriesField.text)
                    }
                }
            }

            Section {
                theme: card.theme
                title: card.sioul.text("bookmarks-card-note")
                Layout.fillWidth: true

                TextArea {
                    id: noteField

                    Layout.fillWidth: true
                    wrapMode: TextEdit.Wrap
                    textFormat: TextEdit.PlainText
                    placeholderText: card.sioul.text("bookmarks-field-note-hint")
                    onEditingFinished: if (card.mark && noteField.text !== card.mark.note) card.change("note", noteField.text)
                }
            }

            // Its ties: a flat list.
            Section {
                visible: card.mark !== null && card.mark.links.length > 0
                theme: card.theme
                title: card.sioul.text("bookmarks-card-ties")
                Layout.fillWidth: true

                Repeater {
                    model: card.mark ? card.mark.links : []

                    delegate: Label {
                        required property string modelData

                        Layout.fillWidth: true
                        text: modelData
                        textFormat: Text.PlainText
                        elide: Text.ElideMiddle
                        color: card.theme.text
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Button {
                    objectName: "bookmarkRemove"
                    flat: true
                    text: card.sioul.text("bookmarks-remove")
                    onClicked: {
                        card.call("remove", { id: card.bookmarkId }, problem => {
                            card.problem = problem
                            if (problem === "") {
                                card.saved()
                                card.close()
                            }
                        })
                    }
                }
                Item {
                    Layout.fillWidth: true
                }
            }
        }
    }

    Connections {
        target: card.sioul

        function onBookmarksAnswered(ticket, answer) {
            const then = card.waiting[ticket]
            if (then === undefined)
                return
            delete card.waiting[ticket]
            then(answer)
        }
    }
}
