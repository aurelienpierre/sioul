// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « For the call », folded, on a task whose type is « call » (docs/written-kit.md, "A call's
// card"): what to say first, the references of the letters and contracts it is about, each to
// copy; once the call is done, « Confirm in writing », a draft to the same contact with what the
// notes say. Made each time from what is there (`callcard`, the task's detail); nothing is kept.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Fold {
    id: call

    required sioul
    required property var window
    required property string uid
    // {say_first, references: [{what, reference, uri}]}.
    required property var about
    // Done, once at least for one that comes back.
    property bool called: false

    objectName: "callTaskCard"
    title: call.sioul.text("call-card")

    ColumnLayout {
        spacing: call.theme.labelGap

        Label {
            Layout.fillWidth: true
            text: call.sioul.text("call-say-first")
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: call.theme.muted
        }
        CopyText {
            objectName: "callSayFirst"
            Layout.fillWidth: true
            sioul: call.sioul
            theme: call.theme
            wrapMode: TextEdit.Wrap
            text: call.about.say_first
        }
        Label {
            visible: call.about.references.length > 0
            Layout.fillWidth: true
            Layout.topMargin: call.theme.rowGap
            text: call.sioul.text("call-references")
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: call.theme.muted
        }
        Repeater {
            model: call.about.references

            delegate: ColumnLayout {
                id: line

                required property var modelData

                Layout.fillWidth: true
                spacing: 0

                CopyText {
                    objectName: "callReference"
                    Layout.fillWidth: true
                    sioul: call.sioul
                    theme: call.theme
                    wrapMode: TextEdit.Wrap
                    text: line.modelData.reference
                }
                Label {
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: line.modelData.what
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.pixelSize: 13
                    color: call.theme.muted
                }
            }
        }
        Label {
            Layout.fillWidth: true
            Layout.topMargin: call.theme.rowGap
            text: call.sioul.text("call-notes")
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: call.theme.muted
        }
        Button {
            objectName: "callConfirm"
            visible: call.called
            text: call.sioul.text("call-confirm")
            icon.name: "mail-send"
            icon.color: call.theme.text
            ToolTip.visible: hovered
            ToolTip.delay: 600
            ToolTip.text: call.sioul.text("call-confirm-about")
            Accessible.description: call.sioul.text("call-confirm-about")
            onClicked: call.window.confirmCall(call.uid)
        }
    }
}
