// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A note of a client's file (ClientsPage.qml): its title, its folder and its
// text, sealed with the file. Kept by Save, over the note as it was read: one
// changed elsewhere meanwhile is said and what was typed stays here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    // The page it stands on (ClientsPage.qml): its acts.
    required property var page
    required property var sioul
    required property var theme

    property var asked: ({ client: "", id: "", folder: "", folders: [] })
    // The note as read; for a new one, blank at once.
    property var note: null
    property string problem: ""
    property bool saving: false
    readonly property var folderIds: [""].concat((dialog.asked.folders || []).filter(f => f.id !== "").map(f => f.id))

    readonly property Asked noteAsk: Asked {
        sioul: dialog.sioul
        onArrived: text => {
            if (!dialog.visible || dialog.note !== null)
                return
            const got = JSON.parse(text)
            if (got.gone)
                dialog.problem = got.problem || ""
            else
                dialog.show(got)
        }
    }

    function show(note) {
        dialog.note = note
        titleField.text = note.title
        textField.show(note.text)
        folderBox.currentIndex = Math.max(0, dialog.folderIds.indexOf(note.folder || ""))
        Qt.callLater(() => (note.title === "" ? titleField : textField).forceActiveFocus())
    }
    function begin(asked) {
        dialog.asked = asked
        dialog.note = null
        dialog.problem = ""
        dialog.saving = false
        titleField.text = ""
        textField.show("")
        dialog.open()
        if (asked.id === "") {
            dialog.show({ id: "", title: "", text: "", folder: asked.folder, generation: "" })
            return
        }
        dialog.noteAsk.kind = "client-note"
        dialog.noteAsk.args = JSON.stringify({ client: asked.client, id: asked.id })
        dialog.noteAsk.text = ""
        dialog.noteAsk.textKey = ""
        dialog.noteAsk.again(true)
    }
    function save() {
        if (dialog.saving || dialog.note === null)
            return
        dialog.saving = true
        dialog.problem = ""
        dialog.page.act("note", { client: dialog.asked.client, id: dialog.asked.id, title: titleField.text.trim(), text: textField.written(), folder: dialog.folderIds[folderBox.currentIndex] || "", generation: dialog.note.generation }, answer => {
            dialog.saving = false
            if (answer.problem !== "")
                dialog.problem = answer.problem
            else
                dialog.close()
        })
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    closePolicy: Popup.CloseOnEscape
    width: Math.min(640, (parent ? dialog.roomWidth : 640) - 2 * dialog.theme.gap)
    title: dialog.sioul.text("clients-note")

    header: DialogHead {
        sioul: dialog.sioul
        theme: dialog.theme
        title: dialog.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            enabled: dialog.note !== null
            spacing: 8

            TextField {
                id: titleField

                objectName: "clientNoteTitle"
                Layout.fillWidth: true
                placeholderText: dialog.sioul.text("clients-note-title")
                Accessible.name: dialog.sioul.text("clients-note-title")
            }
            PlainComboBox {
                id: folderBox

                objectName: "clientNoteFolder"
                visible: dialog.folderIds.length > 1
                Layout.fillWidth: true
                model: [dialog.sioul.text("clients-no-folder")].concat((dialog.asked.folders || []).filter(f => f.id !== "").map(f => dialog.theme.plain(f.name)))
                Accessible.name: dialog.sioul.text("clients-folder")
            }
            MarkdownField {
                id: textField

                objectName: "clientNoteText"
                Layout.fillWidth: true
                Layout.minimumHeight: 220
                theme: dialog.theme
                Accessible.name: dialog.sioul.text("clients-note")
                onFinished: dialog.save()
            }
        }
    }

    footer: DialogFoot {
        sioul: dialog.sioul
        theme: dialog.theme
        mainText: dialog.sioul.text("ui-save")
        mainEnabled: dialog.note !== null && !dialog.saving
        problem: dialog.problem
        onAccepted: dialog.save()
        onRejected: dialog.reject()

        Button {
            objectName: "clientNoteRemove"
            visible: dialog.asked.id !== ""
            flat: true
            text: dialog.sioul.text("ui-remove")
            onClicked: {
                dialog.page.act("remove", { what: "note", client: dialog.asked.client, id: dialog.asked.id })
                dialog.close()
            }
        }
    }
}
