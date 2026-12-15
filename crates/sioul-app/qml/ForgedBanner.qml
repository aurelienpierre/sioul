// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A forged message's banner in the Reader (docs/porch.md, "Forged mail"),
// said before its text: who it claims to be, where the claim was read,
// where it really comes from, and two buttons, "It is genuine" and "Block"
// (only for a sender whose own domain proved the message). While its
// account has no folder for forged mail, the first-time question: one of
// the account's folders, or one made under the name typed, offered as
// « Usurpations ». Sioul never makes that folder by itself.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: banner

    property var sioul
    property var theme
    // The message's banner (`view::ForgedView`), or null for any other message.
    property var forged: null
    // Its folder's purpose: "forged" once it is in the folder for forged mail.
    property string role: ""
    // The first-time question opened.
    property bool asking: false

    readonly property bool needsFolder: banner.forged !== null && banner.forged.account !== "" && banner.forged.folder === ""

    // "genuine", "block" or "forged": the Reader does it.
    signal acted(string action)

    objectName: "forgedBanner"
    visible: banner.forged !== null
    implicitHeight: column.implicitHeight + 16
    radius: 6
    color: "transparent"
    border.width: 1
    border.color: banner.theme.warm

    onForgedChanged: banner.asking = false

    ColumnLayout {
        id: column

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 8
        spacing: 6

        Label {
            objectName: "forgedTitle"
            Layout.fillWidth: true
            text: banner.forged ? banner.forged.title : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.bold: true
            color: banner.theme.warm
        }
        Label {
            objectName: "forgedText"
            Layout.fillWidth: true
            text: banner.forged ? banner.forged.text : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: banner.theme.text
        }
        Flow {
            Layout.fillWidth: true
            spacing: 8

            Button {
                objectName: "forgedGenuine"
                text: banner.sioul.text("forged-genuine")
                onClicked: banner.acted("genuine")
            }
            Button {
                objectName: "forgedBlock"
                visible: banner.forged !== null && banner.forged.block !== ""
                text: banner.forged ? banner.theme.plain(banner.sioul.textWith("forged-block", "who", banner.forged.block)) : ""
                onClicked: banner.acted("block")
            }
            Button {
                objectName: "forgedMove"
                visible: banner.forged !== null && banner.forged.folder !== "" && banner.role !== "forged"
                text: banner.sioul.text("forged-move")
                onClicked: banner.acted("forged")
            }
            Button {
                objectName: "forgedChoose"
                visible: banner.needsFolder && !banner.asking
                text: banner.sioul.text("forged-folder-choose")
                onClicked: banner.asking = true
            }
        }
        // The first time: where this account's forged mail goes, apart from Junk.
        ColumnLayout {
            objectName: "forgedQuestion"
            visible: banner.needsFolder && banner.asking
            Layout.fillWidth: true
            spacing: 6

            Label {
                Layout.fillWidth: true
                text: banner.sioul.text("forged-folder-ask")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: banner.theme.text
            }
            RowLayout {
                visible: banner.forged !== null && banner.forged.choices.length > 0
                Layout.fillWidth: true
                spacing: 8

                ComboBox {
                    id: existing

                    objectName: "forgedExisting"
                    Layout.fillWidth: true
                    model: banner.forged ? banner.forged.choices.map(choice => banner.theme.plain(choice[1])) : []
                }
                Button {
                    objectName: "forgedUse"
                    text: banner.sioul.text("forged-folder-use")
                    onClicked: banner.sioul.forgedFolder(banner.forged.account, banner.forged.choices[existing.currentIndex][0], false)
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                TextField {
                    id: typed

                    objectName: "forgedTyped"
                    Layout.fillWidth: true
                    text: banner.forged ? banner.forged.suggested : ""
                }
                Button {
                    objectName: "forgedCreate"
                    enabled: typed.text.trim() !== ""
                    text: banner.sioul.text("forged-folder-create")
                    onClicked: banner.sioul.forgedFolder(banner.forged.account, typed.text.trim(), true)
                }
            }
        }
    }
}
