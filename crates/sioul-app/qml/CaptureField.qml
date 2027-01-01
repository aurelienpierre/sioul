// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One line, one step of a task: "Call the CAF tomorrow ~15m {30/10}". What the
// line says besides the title shows as chips while typing, so nothing is
// misread silently; Enter makes the step, in its task's list, Escape empties
// the line. A task of its own is made in its form, its domain and list first
// (a line for a whole task went on 30 November 2026).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: capture

    // Sioul's backend (backend.rs): its words in your language and what it does. The
    // core reads the line there (`capture`).
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The task the steps are made in: nothing is made until it is.
    property string parentUid: ""
    // What the line says while empty.
    property string placeholder: capture.sioul.text("task-add-step")
    // What the line says, read by the core as it is typed (`capture`): the chips
    // shown, and the task's fields.
    readonly property var parsed: line.text.trim() === "" ? ({ chips: [], edit: {} }) : JSON.parse(capture.sioul.capture(line.text))

    // A step was made from the line, by its UID.
    signal added(string uid)

    // The keyboard's focus given to the line.
    function focusLine() {
        line.forceActiveFocus()
    }

    // The line given: its step made; what was not made stays in the line.
    function give() {
        if (line.text.trim() === "" || capture.parentUid === "")
            return
        const answer = JSON.parse(capture.sioul.addStep(line.text, capture.parentUid))
        if (answer.uid) {
            line.clear()
            capture.added(answer.uid)
        }
    }

    spacing: 4

    TextField {
        id: line

        Layout.fillWidth: true
        placeholderText: capture.theme.plain(capture.placeholder)
        Accessible.name: capture.placeholder
        // This Escape is the field's, before the card's or the page's beside it.
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Escape && line.text !== "")
                event.accepted = true
        }
        Keys.onEscapePressed: line.clear()
        onAccepted: capture.give()
    }

    // What the line says besides its title.
    Flow {
        visible: capture.parsed.chips.length > 0
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: capture.parsed.chips

            delegate: Rectangle {
                id: chip

                required property var modelData

                implicitWidth: chipText.implicitWidth + 16
                implicitHeight: chipText.implicitHeight + 6
                radius: height / 2
                color: capture.theme.surface
                border.color: capture.theme.line

                Label {
                    id: chipText

                    anchors.centerIn: parent
                    text: capture.sioul.text("chip-" + chip.modelData.kind) + "  " + (chip.modelData.kind === "kind" ? capture.sioul.text("task-kind-" + chip.modelData.value) : chip.modelData.value)
                    textFormat: Text.PlainText
                    font.pixelSize: 12
                    color: capture.theme.text
                }
            }
        }
    }
}
