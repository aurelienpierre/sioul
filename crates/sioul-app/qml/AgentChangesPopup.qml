// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What AI agents changed these 30 days, the latest first (docs/mcp.md):
// opened from Settings ▸ AI agents. Each says what the window said then and
// when, with Undo while everything it wrote is still as it left it. Read off
// the window's thread (Asked.qml, "agent-changes"), undone by the forms'
// thread (`agentUndo`), then read again.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

LinePopup {
    id: popup

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The Undo asked and not answered yet, by its token; "" for none.
    property string pending: ""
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
        kind: "agent-changes"
    }

    function undo(row) {
        if (popup.pending !== "")
            return
        popup.pending = "agent-undo " + row.at + " " + Date.now()
        popup.sioul.agentUndo(popup.pending, JSON.stringify({ at: row.at, line: row.line }))
    }

    objectName: "agentChangesPopup"
    wanted: 480
    gap: 10
    onAboutToShow: asked.again()

    Connections {
        target: popup.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            if (popup.pending === "" || token !== popup.pending)
                return
            popup.pending = ""
            const problem = JSON.parse(answer || "{}").problem || ""
            popup.sioul.status = problem !== "" ? problem : popup.sioul.text("agent-changes-undone")
            asked.again()
        }
    }

    Label {
        Layout.fillWidth: true
        text: popup.sioul.text("agent-changes-title")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.weight: Font.DemiBold
        color: popup.theme.text
        Accessible.role: Accessible.Heading
    }
    Label {
        objectName: "agentChangesAbout"
        Layout.fillWidth: true
        text: popup.sioul.text(!asked.known ? "settings-reading" : popup.rows.length === 0 ? "agent-changes-none" : "agent-changes-about")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: popup.theme.muted
    }
    Repeater {
        model: popup.rows

        delegate: RowLayout {
            id: row

            required property var modelData

            objectName: "agentChange"
            Layout.fillWidth: true
            spacing: 8

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Label {
                    Layout.fillWidth: true
                    // Titles from your data: never read as rich text.
                    text: row.modelData.line
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: popup.theme.text
                }
                Label {
                    Layout.fillWidth: true
                    text: row.modelData.when
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: popup.theme.muted
                }
            }
            Button {
                objectName: "agentChangeUndo"
                visible: row.modelData.undo === true
                enabled: popup.pending === ""
                text: popup.sioul.text("ui-undo")
                Accessible.description: popup.theme.plain(row.modelData.line)
                onClicked: popup.undo(row.modelData)
            }
        }
    }
}
