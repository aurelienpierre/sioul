// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a task or an event needs (« Ce qu'il faut », docs/supplies.md, shared
// supplies B4): a line each, its quantity then its name, as typed
// (« 250 g beurre »). A press on a line edits it in place; emptied, it goes.
// One field adds a line, typed in one go. Each change gives every line back
// at once (`edited`), as their words; Sioul reads quantity, unit and name.
// The words are the person's own, drawn plain. Fits a phone's width.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: lines

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The lines, each as its words: ["250 g Beurre doux", "6 Œufs"].
    property var value: []
    // Whose lines they are, where a card shows one thing after another: another one's are other
    // rows, and never take the words being typed in these.
    property var whose: undefined
    // Lines can be changed (a thing you only read: shown, never changed).
    property bool editable: true

    // A line changed, added or taken off: every line as it is now.
    signal edited(var value)
    // Typing began in one of the lines: their place stays, whatever is read meanwhile.
    signal begun()

    spacing: 2

    function changed(index, words) {
        const value = lines.value.slice()
        const typed = String(words).trim()
        if (index < 0) {
            if (typed === "")
                return
            value.push(typed)
        } else if (typed === "") {
            value.splice(index, 1)
        } else if (typed !== value[index]) {
            value[index] = typed
        } else {
            return
        }
        lines.edited(value)
    }

    // Words whose line is gone: in sight in the field that adds one, which keeps them as it is left.
    function keepWords(words) {
        adding.text = [adding.text.trim(), words.trim()].filter(w => w !== "").join(" ")
        adding.forceActiveFocus()
    }

    KeptRows {
        id: lineRows

        list: lines.value
        whose: lines.whose
        // The line typed in was taken out elsewhere: its words go on in the field that adds one.
        onTypedGone: words => lines.keepWords(words)

        delegate: FormField {
            id: line

            required property int rowKey
            readonly property string modelData: lineRows.entry(line.rowKey)
            required property int index

            objectName: "needLine:" + line.index
            Layout.fillWidth: true
            readOnly: !lines.editable
            given: [lines.theme.plain(line.modelData)]
            background: Rectangle {
                color: line.activeFocus ? lines.theme.surface : "transparent"
                radius: 4
            }
            Accessible.name: line.modelData
            onTextEdited: lines.begun()
            onEditingFinished: {
                if (line.index < 0)
                    return
                lineRows.keeper.sent = { key: line.rowKey, words: line.text }
                lines.changed(line.index, line.text)
            }
        }
    }
    FormField {
        id: adding

        whose: lines.whose
        given: [""]

        objectName: "needAdd"
        visible: lines.editable
        Layout.fillWidth: true
        placeholderText: lines.sioul.text("needs-add")
        Accessible.name: lines.sioul.text("needs-add")
        onAccepted: {
            lines.changed(-1, adding.text)
            adding.text = ""
        }
        onTextEdited: lines.begun()
        // Escape gives up what is typed here, before the card closes and keeps it.
        Keys.onShortcutOverride: event => {
            if (event.key === Qt.Key_Escape && adding.text !== "")
                event.accepted = true
        }
        Keys.onEscapePressed: adding.clear()
        // Left without Enter, what was typed is kept too.
        onEditingFinished: {
            if (adding.text.trim() !== "") {
                lines.changed(-1, adding.text)
                adding.text = ""
            }
        }
    }
}
