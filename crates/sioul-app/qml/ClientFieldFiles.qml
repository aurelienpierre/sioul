// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A record's field of attachments (ClientRowDialog.qml): each of its
// attachments of the client's file, which opens from here and is taken out of
// the field alone, the file keeping it; another of the file's to add, or one
// from this device, added to the file first. Each change gives every id back
// at once (`edited`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: held

    required property var sioul
    required property var theme
    // The field's name.
    required property string what
    // The attachments of the client's file: [{id, name}].
    property var files: []
    // The field's own, by id.
    property var value: []

    signal edited(var value)
    signal opened(string id)
    // A file of this device's to add.
    signal wanted

    readonly property var others: held.files.filter(f => held.value.indexOf(f.id) < 0)

    spacing: 4

    Repeater {
        model: held.value

        delegate: RowLayout {
            id: one

            required property string modelData
            required property int index
            readonly property var file: held.files.find(f => f.id === one.modelData) || null
            readonly property string name: one.file !== null ? one.file.name : held.sioul.text("clients-file-gone")

            Layout.fillWidth: true
            spacing: 6

            Button {
                objectName: "clientFieldFile:" + one.index
                Layout.fillWidth: true
                Layout.minimumWidth: 90
                Layout.maximumWidth: implicitWidth
                enabled: one.file !== null
                flat: true
                text: held.theme.plain(one.name)
                onClicked: held.opened(one.modelData)
            }
            RemoveButton {
                objectName: "clientFieldFileOut:" + one.index
                implicitWidth: implicitHeight
                what: held.sioul.textWith("clients-file-take-out", "name", one.name)
                onClicked: held.edited(held.value.filter(id => id !== one.modelData))
            }
        }
    }
    PlainComboBox {
        id: pick

        objectName: "clientFieldFilePick"
        visible: held.others.length > 0
        Layout.fillWidth: true
        model: [held.sioul.text("clients-file-take")].concat(held.others.map(f => held.theme.plain(f.name)))
        currentIndex: 0
        Accessible.name: held.what + ": " + held.sioul.text("clients-file-take")
        onActivated: index => {
            if (index === 0)
                return
            const id = held.others[index - 1].id
            pick.currentIndex = 0
            held.edited(held.value.concat([id]))
        }
    }
    Button {
        objectName: "clientFieldFileAdd"
        flat: true
        text: held.sioul.text("clients-file-add")
        icon.name: "list-add"
        icon.color: held.theme.text
        onClicked: held.wanted()
    }
}
