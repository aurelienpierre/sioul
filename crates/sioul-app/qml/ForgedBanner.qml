// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A forged message's banner in the Reader (docs/porch.md, "Forged mail"),
// said before its text: who it claims to be, where the claim was read,
// where it really comes from, and "Block" (only for a sender whose own
// domain proved the message). Legitimate, usurped or spam is the card's one
// control (StandingControl.qml), never a button here.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: banner

    property var sioul
    property var theme
    // The message's banner (`view::ForgedView`), or null for any other message.
    property var forged: null

    // "Block" pressed: the Reader blocks the sender.
    signal blocked

    objectName: "forgedBanner"
    visible: banner.forged !== null
    implicitHeight: column.implicitHeight + 16
    radius: 6
    color: "transparent"
    border.width: 1
    border.color: banner.theme.warm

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
        Button {
            objectName: "forgedBlock"
            visible: banner.forged !== null && banner.forged.block !== ""
            text: banner.forged ? banner.theme.plain(banner.sioul.textWith("forged-block", "who", banner.forged.block)) : ""
            onClicked: banner.blocked()
        }
    }
}
