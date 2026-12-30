// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What AI agents still reach on a profile from before 15 December 2026
// (docs/mcp.md, "What reaches agents"): a profile made since starts closed,
// an older one kept what its agents reached, and nothing said so. A calm
// card on the Porch, once on any device: « Voir ce qu’ils atteignent » opens
// Settings ▸ AI agents, « Laisser ainsi » or the cross puts it away; either
// way it is answered (`[mcp] earlier_said`), and no access changes by it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Panel {
    id: card

    // Sioul's backend (backend.rs): its words, and whether there is something to say.
    required property var sioul
    // The main window (main.qml), which opens Settings ▸ AI agents.
    required property var window
    readonly property bool toSay: {
        try {
            return (JSON.parse(card.sioul.features || "{}") || {}).agents_kept === true
        } catch (e) {
            return false
        }
    }
    // Answered in this run: gone at once, before the settings are read again.
    property bool answered: false

    function answer() {
        card.answered = true
        card.sioul.setSetting("mcp.earlier_said", JSON.stringify(true))
    }

    objectName: "agentsKept"
    visible: card.toSay && !card.answered

    ColumnLayout {
        anchors.fill: parent
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Label {
                objectName: "agentsKeptSaid"
                Layout.fillWidth: true
                text: card.sioul.text("agents-kept-said")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: card.theme.text
            }
            CardClose {
                Layout.alignment: Qt.AlignTop
                sioul: card.sioul
                theme: card.theme
                onClicked: card.answer()
            }
        }
        Flow {
            Layout.fillWidth: true
            spacing: 8

            Button {
                objectName: "agentsKeptSee"
                text: card.sioul.text("agents-kept-see")
                onClicked: {
                    card.answer()
                    card.window.showParameters("ai")
                }
            }
            Button {
                objectName: "agentsKeptLeave"
                flat: true
                text: card.sioul.text("agents-kept-leave")
                onClicked: card.answer()
            }
        }
    }
}
