// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Agenda ⚙ ▸ Copies of removed agendas (9 December 2026; docs/client.md,
// "Agendas on their servers"): the copy set aside before each removal of an
// agenda or a list (the last one of each, `agendamoves::copies`), the way
// back since a removal has no Undo. Each one says what it held and when; it
// is put back into an agenda or a list of yours that takes its items (each
// keeps its UID; meetings with others and items already there stay out, and
// it says so), saved as a calendar file that any calendar program opens, or
// removed for good on a second press. Shown only when there is one. Read off
// the window's thread (`ask`'s "removed-copies": it reads every copy).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

ColumnLayout {
    id: copies

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // {copies: [{file, name, when, line, events, tasks}], into: [{id, label, events, tasks}]}.
    property var view: ({ copies: [], into: [] })
    property string problem: ""
    // The copy whose removal is asked, by its file name.
    property string forgetting: ""

    function read() {
        asked.again()
    }
    readonly property Asked asked: Asked {
        sioul: copies.sioul
        kind: "removed-copies"
        direct: () => copies.sioul.removedCopies() || "{}"
        onArrived: text => {
            try {
                copies.view = JSON.parse(text)
            } catch (e) {
                copies.view = { copies: [], into: [] }
            }
            if (!copies.view.copies)
                copies.view = { copies: [], into: [] }
        }
    }

    // Something to show: a copy is kept.
    readonly property bool any: (copies.view.copies || []).length > 0

    // The places that take every kind a copy holds.
    function placesFor(copy) {
        return (copies.view.into || []).filter(p => (copy.events === 0 || p.events) && (copy.tasks === 0 || p.tasks))
    }

    objectName: "removedCopies"
    visible: copies.any
    spacing: copies.theme.rowGap
    Component.onCompleted: copies.read()

    Connections {
        target: copies.sioul

        // An agenda removed, or a copy put back, here or on another device.
        function onAgendasChanged() {
            copies.read()
        }
    }

    ManualHeading {
        Layout.topMargin: copies.theme.gap
        sioul: copies.sioul
        theme: copies.theme
        text: copies.sioul.text("agenda-copies")
        minor: true
        notes: [{ text: copies.sioul.text("agenda-copies-about") }]
    }

    KeptRows {
        id: copyRows

        keyOf: copy => copy.file
        list: copies.view.copies || []

        delegate: ColumnLayout {
            id: one

            required property int rowKey
            readonly property var modelData: copyRows.entry(one.rowKey)
            readonly property var places: copies.placesFor(one.modelData)

            objectName: "removedCopy"
            Layout.fillWidth: true
            Layout.maximumWidth: copies.theme.readable
            spacing: 4

            Label {
                objectName: "removedCopyName"
                Layout.fillWidth: true
                text: one.modelData.name
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: copies.theme.text
            }
            Label {
                objectName: "removedCopyLine"
                Layout.fillWidth: true
                text: [one.modelData.line, one.modelData.when].filter(t => (t || "") !== "").join(" · ")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: copies.theme.muted
            }
            // Put back into a place of yours that takes what it holds.
            Flow {
                visible: one.places.length > 0
                Layout.fillWidth: true
                spacing: 8

                Label {
                    height: intoChoice.height
                    verticalAlignment: Text.AlignVCenter
                    text: copies.sioul.text("agenda-copy-put-back-into")
                    color: copies.theme.text
                }
                PlainComboBox {
                    id: intoChoice

                    objectName: "removedCopyInto"
                    width: Math.min(implicitWidth, one.width)
                    model: one.places.map(p => copies.theme.plain(p.label))
                    Accessible.name: copies.sioul.text("agenda-copy-put-back-into")
                }
                Button {
                    objectName: "removedCopyPutBack"
                    text: copies.sioul.text("agenda-copy-put-back-button")
                    onClicked: if (intoChoice.currentIndex >= 0) {
                        copies.problem = copies.sioul.putBackCopy(one.modelData.file, one.places[intoChoice.currentIndex].id)
                        copies.read()
                    }
                }
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8

                Button {
                    objectName: "removedCopySave"
                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                    text: copies.sioul.text("agenda-copy-save")
                    onClicked: {
                        saveFile.file = one.modelData.file
                        saveFile.open()
                    }
                }
                Button {
                    objectName: "removedCopyForget"
                    visible: copies.forgetting !== one.modelData.file
                    flat: true
                    text: copies.sioul.text("agenda-copy-forget")
                    onClicked: copies.forgetting = one.modelData.file
                }
                Button {
                    objectName: "removedCopyForgetConfirm"
                    width: Math.min(implicitWidth, parent.width > 0 ? parent.width : implicitWidth)
                    visible: copies.forgetting === one.modelData.file
                    text: copies.sioul.text("agenda-copy-forget-confirm")
                    onClicked: {
                        copies.problem = copies.sioul.forgetRemovedCopy(one.modelData.file)
                        copies.forgetting = ""
                        copies.read()
                    }
                }
                Button {
                    visible: copies.forgetting === one.modelData.file
                    flat: true
                    text: copies.sioul.text("agenda-keep")
                    onClicked: copies.forgetting = ""
                }
            }
        }
    }

    Label {
        objectName: "removedCopiesProblem"
        visible: copies.problem !== ""
        Layout.fillWidth: true
        text: copies.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: copies.theme.warm
    }

    // Where a copy is saved: a calendar file (.ics).
    FileDialog {
        id: saveFile

        property string file: ""

        fileMode: FileDialog.SaveFile
        defaultSuffix: "ics"
        nameFilters: ["iCalendar (*.ics)"]
        onAccepted: copies.problem = copies.sioul.saveRemovedCopy(saveFile.file, saveFile.selectedFile.toString())
    }
}
