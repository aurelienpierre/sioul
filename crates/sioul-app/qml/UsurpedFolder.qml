// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Usurped chosen on a message whose account has no folder for usurped mail
// yet (docs/porch.md, "Spam, usurped or legitimate"): the first-time
// question, in the card. One of the account's folders, or one made under the
// name typed, offered as « Usurpations ». Sioul never makes that folder by
// itself. Once it is set, Rust reads the message again (its card shows the
// folder) and moves it there, with Undo (`mail::forged_folder`).

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Rectangle {
    id: question

    required property var sioul
    required property var theme
    // The message's state (`view::StandingView`): its account, folders and the name offered.
    property var standing: null
    // The message Usurped was chosen on: moved once the folder is set.
    property string messageKey: ""
    // "Cancel": nothing chosen, nothing moved.
    signal cancelled

    objectName: "usurpedFolder"
    implicitHeight: column.implicitHeight + 16
    radius: 6
    color: "transparent"
    border.width: 1
    border.color: question.theme.warm

    ColumnLayout {
        id: column

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 8
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: question.sioul.text("standing-folder-ask-short")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: question.theme.text
            }
            ManualButton {
                sioul: question.sioul
                theme: question.theme
                notes: [{ text: question.sioul.text("standing-folder-ask") }]
            }
        }
        // One of its folders: a box of those that could hold usurped mail.
        RowLayout {
            visible: question.standing !== null && question.standing.choices.length > 0
            Layout.fillWidth: true
            spacing: 8

            ComboBox {
                id: existing

                objectName: "usurpedExisting"
                Layout.fillWidth: true
                model: question.standing ? question.standing.choices.map(choice => question.theme.plain(choice[1])) : []
            }
            Button {
                objectName: "usurpedUse"
                text: question.sioul.text("forged-folder-use")
                onClicked: question.sioul.forgedFolder(question.standing.account, question.standing.choices[existing.currentIndex][0], false, question.messageKey)
            }
        }
        // Or one made under the name typed.
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            TextField {
                id: typed

                objectName: "usurpedTyped"
                Layout.fillWidth: true
                text: question.standing ? question.standing.suggested : ""
            }
            Button {
                objectName: "usurpedCreate"
                enabled: typed.text.trim() !== ""
                text: question.sioul.text("forged-folder-create")
                onClicked: question.sioul.forgedFolder(question.standing.account, typed.text.trim(), true, question.messageKey)
            }
        }
        Button {
            objectName: "usurpedCancel"
            Layout.alignment: Qt.AlignRight
            flat: true
            text: question.sioul.text("ui-cancel")
            onClicked: question.cancelled()
        }
    }
}
