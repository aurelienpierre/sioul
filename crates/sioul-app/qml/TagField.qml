// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A thing's tags being written (docs/looks.md): each a chip with its look
// (TagChip.qml), × taking it off, then a field where more are typed,
// separated by commas, added on Enter. Each type keeps its own set of tags
// (`kind`). The form reads `written()`, what is still typed included.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: field

    required property var sioul
    required property var theme
    // Its type's tags: "paper", "letter"… (sioul_core::looks::KINDS).
    property string kind: ""
    // The tags, each once.
    property var tags: []

    // Tags added from `text`, "car, home": each trimmed, each once, compared without case.
    function add(text) {
        const out = field.tags.slice()
        for (const part of (text || "").split(",")) {
            const name = part.trim()
            if (name !== "" && !out.some(t => t.toLowerCase() === name.toLowerCase()))
                out.push(name)
        }
        field.tags = out
        input.text = ""
    }

    // The tags as the form sends them, what is still typed included: "car, home".
    function written() {
        field.add(input.text)
        return field.tags.join(", ")
    }

    spacing: 6

    Flow {
        objectName: "tagFieldChips"
        visible: field.tags.length > 0
        Layout.fillWidth: true
        spacing: 6

        Repeater {
            model: field.tags

            delegate: TagChip {
                required property string modelData

                theme: field.theme
                kind: field.kind
                name: modelData
                removable: true
                removeName: field.sioul.textWith("tag-remove", "tag", modelData)
                onRemoveAsked: field.tags = field.tags.filter(t => t !== modelData)
            }
        }
    }
    TextField {
        id: input

        objectName: "tagFieldInput"
        Layout.fillWidth: true
        placeholderText: field.sioul.text("tag-add-hint")
        Accessible.name: field.sioul.text("tag-add")
        onAccepted: field.add(input.text)
    }
}
