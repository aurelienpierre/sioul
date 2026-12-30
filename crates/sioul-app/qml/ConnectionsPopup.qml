// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The last connections of this device (docs/connections.md), the newest
// first: opened by a press on the status line's sentence (StatusLine.qml),
// that sentence whole at its head, or from Settings ▸ Problems. Each says
// what asked and its server, why it failed, what left this device, when and
// how much. Read only; read off the window's thread (Asked.qml, "connections").

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

LinePopup {
    id: popup

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The sentence it was opened from, whole; "" for none.
    property string sentence: ""
    readonly property var rows: {
        try {
            return JSON.parse(asked.text || "[]")
        } catch (e) {
            return []
        }
    }
    readonly property Asked asked: Asked {
        id: asked

        sioul: popup.sioul
        kind: "connections"
    }

    objectName: "connectionsPopup"
    wanted: 440
    gap: 8
    onAboutToShow: asked.again()

    Label {
        objectName: "connectionsSentence"
        visible: popup.sentence !== ""
        Layout.fillWidth: true
        text: popup.sentence
        // Server answers and file names: never read as rich text.
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: popup.theme.text
    }
    Label {
        Layout.fillWidth: true
        text: popup.sioul.text("connections-title")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.weight: Font.DemiBold
        color: popup.theme.text
        Accessible.role: Accessible.Heading
    }
    Label {
        objectName: "connectionsNone"
        visible: popup.rows.length === 0
        Layout.fillWidth: true
        text: popup.sioul.text(asked.known ? "connections-none" : "settings-reading")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: popup.theme.muted
    }
    Repeater {
        model: popup.rows

        delegate: ColumnLayout {
            id: row

            required property var modelData

            objectName: "connectionRow"
            Layout.fillWidth: true
            spacing: 1

            Label {
                Layout.fillWidth: true
                text: row.modelData.title
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: popup.theme.text
            }
            Repeater {
                model: [row.modelData.error, row.modelData.carries, row.modelData.line].filter(said => said !== "")

                delegate: Label {
                    id: said

                    required property string modelData

                    Layout.fillWidth: true
                    text: said.modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: said.modelData === row.modelData.error ? popup.theme.text : popup.theme.muted
                }
            }
        }
    }
}
