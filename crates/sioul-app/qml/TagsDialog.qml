// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A thing's tags changed on their own (docs/looks.md): the tags as chips,
// the field to add more (TagField.qml), Save. A letter's, whose card has no
// form of its own.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: dialog

    required property var sioul
    required property var theme
    property string problem: ""
    // What Save says: the tags as typed ("car, home"); returns what went wrong, else "".
    property var save: text => ""

    // Its tags shown, `title` naming the thing.
    function edit(title, kind, tags, save) {
        dialog.title = title
        tagField.kind = kind
        tagField.tags = (tags || []).slice()
        dialog.save = save
        dialog.problem = ""
        dialog.open()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(480, (parent ? dialog.roomWidth : 480) - 2 * dialog.theme.gap)

    contentItem: ColumnLayout {
        spacing: 8

        TagField {
            id: tagField

            Layout.fillWidth: true
            sioul: dialog.sioul
            theme: dialog.theme
        }
        Label {
            visible: dialog.problem !== ""
            Layout.fillWidth: true
            text: dialog.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: dialog.theme.warm
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Item {
                Layout.fillWidth: true
            }
            Button {
                text: dialog.sioul.text("ui-cancel")
                onClicked: dialog.close()
            }
            Button {
                objectName: "tagsSave"
                highlighted: true
                text: dialog.sioul.text("ui-save")
                onClicked: {
                    dialog.problem = dialog.save(tagField.written())
                    if (dialog.problem === "")
                        dialog.close()
                }
            }
        }
    }
}
