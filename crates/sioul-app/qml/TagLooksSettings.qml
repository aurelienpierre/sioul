// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A type's tags with their looks (docs/looks.md), in that type's own
// settings: Tasks ⚙ and Agenda ⚙ show the categories tasks and events share;
// Notes ⚙ the notes' tags, Contacts ⚙ the contacts' categories, and so on
// for bookmarks, supplies, papers and letters, each type its own set.
// Each tag as every list shows it (TagChip.qml), then "Icon and colour…",
// which opens the one editing block (TagLookEditor.qml in TagLookDialog.qml).
// The tags are those in use (the open tasks' categories and those of the
// events the agenda has read, its days from today; the others'
// `tagsInUse`) and those given a look already.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    // Its type's tags: "category", "note", "group"… (sioul_core::looks::KINDS).
    property string kind: "category"
    // What it is, in a sentence: the setting's own, said first.
    property string about: ""
    // The tags in use, read when the block shows.
    property var inUse: []

    // In use, then those with a look only; each once, compared without case.
    readonly property var names: {
        const out = []
        const seen = {}
        const add = name => {
            const key = block.theme.tagKey(block.kind, name)
            if (key !== "" && !seen[key]) {
                seen[key] = true
                out.push(name)
            }
        }
        block.inUse.forEach(add)
        Object.keys((block.theme.tagLooks || {})[block.kind] || {}).forEach(add)
        return out
    }

    // The categories of the events the agenda has read (`sioul.agenda`, its days
    // from today: each row's `detail.categories`), so that an event's category
    // gets a look as a task's does (the sync audit of 12 December 2026: Agenda ⚙
    // listed the tasks' categories alone, and an event's could not be given one).
    function eventCategories() {
        const out = []
        const walk = value => {
            if (Array.isArray(value)) {
                value.forEach(walk)
            } else if (value !== null && typeof value === "object") {
                for (const key in value) {
                    if (key === "categories" && Array.isArray(value[key]))
                        value[key].forEach(name => {
                            if (typeof name === "string")
                                out.push(name)
                        })
                    else
                        walk(value[key])
                }
            }
        }
        try {
            walk(JSON.parse(typeof block.sioul.agenda === "string" && block.sioul.agenda !== "" ? block.sioul.agenda : "{}"))
        } catch (e) {
            return []
        }
        return out
    }

    function read() {
        // The tasks' categories as a task's card offers them (`work::task_choices`: {projects,
        // kinds, categories}, from what the plan last read: no read of the stores here). Not
        // `taskChoices`, the time dialog's list of tasks, an array with no `categories`.
        if (block.kind === "category" && typeof block.sioul.taskCardChoices === "function")
            block.inUse = (JSON.parse(block.sioul.taskCardChoices() || "{}").categories || []).concat(block.eventCategories())
        else if (block.kind !== "category" && typeof block.sioul.tagsInUse === "function")
            block.inUse = JSON.parse(block.sioul.tagsInUse(block.kind) || "[]")
    }

    spacing: 6
    // A new reading in place (`ties_read`, the first one too): the tags in use read again.
    readonly property Connections reread: Connections {
        target: block.sioul
        ignoreUnknownSignals: true

        function onTiesRead() {
            if (block.visible)
                block.read()
        }
    }
    Component.onCompleted: block.read()
    onVisibleChanged: if (visible) block.read()

    Label {
        visible: block.about !== ""
        Layout.fillWidth: true
        text: block.about
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.muted
    }
    Label {
        visible: block.names.length === 0
        Layout.fillWidth: true
        text: block.sioul.text(block.kind === "category" ? "looks-none" : "looks-none-" + block.kind)
        wrapMode: Text.Wrap
        color: block.theme.muted
    }
    Repeater {
        model: block.names

        delegate: RowLayout {
            id: one

            required property string modelData

            objectName: "tagLooksRow:" + one.modelData
            Layout.fillWidth: true
            spacing: 6

            TagChip {
                theme: block.theme
                kind: block.kind
                name: one.modelData
            }
            Item {
                Layout.fillWidth: true
            }
            Button {
                objectName: "tagLooksEdit:" + one.modelData
                flat: true
                text: block.sioul.text("look-edit")
                onClicked: lookDialog.edit(block.kind, one.modelData, "", false)
            }
        }
    }

    TagLookDialog {
        id: lookDialog

        sioul: block.sioul
        theme: block.theme
    }
}
