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
    // Which opening of the form this is: an answer that comes once it was left for another is the
    // page's to say (ClientsPage.qml), and changes nothing here.
    property int turn: 0
    // Its folder, and whether it was chosen here: one that was not is never written.
    property string folder: ""
    property bool chosen: false
    // The file's folders: those of its page, which may come after the note (opened from the search).
    readonly property var folders: (dialog.page.file && dialog.page.file.id === dialog.asked.client && dialog.page.file.folders || dialog.asked.folders || []).filter(f => f.id !== "")
    readonly property var folderIds: [""].concat(dialog.folders.map(f => f.id))
    // Its own health mark, as the form holds it; its folder's, in words, which it can't take off ("" none).
    property bool health: false
    readonly property string healthBy: dialog.byFolder(dialog.folder)
    // The mark was ticked by leaving the folder that says it, not by hand: back in it, it goes.
    property bool carried: false

    function byFolder(id) {
        return (dialog.folders.find(f => f.id === id) || {}).health_by || ""
    }
    // Marked as far as this device knows, and not only in doubt.
    function marks(id) {
        return dialog.byFolder(id) !== "" && dialog.folders.find(f => f.id === id).health_unknown !== true
    }
    // Out of the folder that made it health, the note keeps the mark as its own, ticked in sight;
    // out of one this device does not know, nothing is ticked for it.
    function choose(folder) {
        const was = dialog.marks(dialog.folder)
        dialog.folder = folder
        dialog.chosen = true
        if (was && !dialog.marks(folder) && !dialog.health && dialog.marks(dialog.note.folder || ""))
            dialog.health = dialog.carried = true
        else if (dialog.marks(folder) && dialog.carried)
            dialog.health = dialog.carried = false
    }

    readonly property Asked noteAsk: Asked {
        sioul: dialog.sioul
        fresh: true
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
        dialog.folder = note.folder || ""
        dialog.health = note.health === true
        dialog.carried = false
        dialog.chosen = note.id === ""
        dialog.place()
        Qt.callLater(() => (note.title === "" ? titleField : textField).forceActiveFocus())
    }
    // The box on the note's folder; on nothing when it is not among those listed.
    function place() {
        folderBox.currentIndex = dialog.folderIds.indexOf(dialog.folder)
    }
    function begin(asked) {
        dialog.turn += 1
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
        dialog.noteAsk.again(true)
    }
    function save() {
        if (dialog.saving || dialog.note === null)
            return
        dialog.saving = true
        dialog.problem = ""
        const turn = dialog.turn
        const asked = { client: dialog.asked.client, id: dialog.asked.id, title: titleField.text.trim(), text: textField.written(), generation: dialog.note.generation }
        if (dialog.chosen)
            asked.folder = dialog.folder
        // Said too when the folder no longer says it: unticked there, it is not health.
        if (dialog.health !== (dialog.note.health === true) || dialog.healthBy === "" && dialog.byFolder(dialog.note.folder || "") !== "")
            asked.health = dialog.health
        dialog.page.act("note", asked, answer => {
            if (turn !== dialog.turn)
                return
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
                model: [dialog.sioul.text("clients-no-folder")].concat(dialog.folders.map(f => dialog.theme.plain(f.name)))
                Accessible.name: dialog.sioul.text("clients-folder")
                onModelChanged: dialog.place()
                onActivated: index => dialog.choose(dialog.folderIds[index] || "")
            }
            HealthMark {
                objectName: "clientNoteHealth"
                Layout.fillWidth: true
                sioul: dialog.sioul
                theme: dialog.theme
                on: dialog.health
                by: dialog.healthBy
                onMarked: on => {
                    dialog.health = on
                    dialog.carried = false
                }
            }
            MarkdownBar {
                Layout.fillWidth: true
                sioul: dialog.sioul
                theme: dialog.theme
                field: textField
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
