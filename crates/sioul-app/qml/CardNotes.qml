// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A card's notes, in Markdown, read or written in the same place (a task's,
// an appointment's: docs/qt-quick.md, "Reading and editing a card in
// place"). Read, they are drawn (Description.qml), their boxes ticked where
// the card allows it; edited, they are the text as written, in the reading
// font, with "Add a list to tick" under it, and the press that opens the
// card's other fields in its own form when it has one (`moreText`). The
// field is made only while the card is edited: a card read keeps its
// objects few. The Markdown editor's bar (one field for every Markdown
// text, next/markdown-editor.md) goes here.
//
// While they are edited the text is the block's own: a reading of the item
// meanwhile (another device, an agent, a tick) follows into it only while
// nothing was typed, and never types over what was. What was typed is given
// to the card to save (`saveAsked`) when the field is left, and when the
// card asks (`commit`: it goes back to reading, to another thing, or
// closes); the card's save gives the item those notes, and the block knows
// they are saved when the item says them (`markdown`).
//
//     CardNotes {
//         sioul: card.sioul
//         theme: card.theme
//         window: card.window
//         markdown: card.notes
//         editing: card.editing
//         onSaveAsked: text => card.saveNotes(text)
//     }

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import com.aurelienpierre.sioul

ColumnLayout {
    id: block

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The window (main.qml): an address in the notes opens a new message there.
    required property var window
    // The notes as the item holds them, in Markdown.
    property string markdown: ""
    // Written here (the card is edited), or read.
    property bool editing: false
    // Can be written: else the field shows them greyed while the card is edited.
    property bool writable: true
    // Reading: the boxes ticked, an item made a step or a task (Description.qml).
    property alias tickable: read.tickable
    property alias converts: read.converts
    property alias steps: read.steps
    // While edited, a press for the card's other fields in its own form ("" for none).
    property string moreText: ""
    // The notes the text started from: what the item held when editing began, or last saved.
    property string started: ""
    // The text as typed (the field's, kept here so that the field can come and go).
    property string text: ""
    // Something typed that the item does not hold yet.
    readonly property bool changed: block.editing && block.text !== block.started
    // Shown: the field while edited, the notes while read when there are some.
    readonly property bool shown: block.editing || block.markdown.trim() !== ""
    // Their parts, for the cards and the window's tests; the field null while read.
    readonly property alias reading: read
    readonly property var field: editor.item ? editor.item.field : null

    // An item of the checklist ticked, by its line: "toggle", "done", "open" or "skipped".
    signal check(int line, string state)
    // An item made a step ("step") or a task ("task"), by its line.
    signal convert(int line, string to)
    // What was typed, to be saved.
    signal saveAsked(string text)
    // The card's other fields asked for (`moreText`).
    signal moreAsked

    // The text given the item's notes: editing begins, or nothing was typed since.
    function begin() {
        block.started = block.markdown
        block.text = block.markdown
        if (block.field !== null && block.field.text !== block.markdown)
            block.field.text = block.markdown
    }

    // What was typed, given to the card to save now: true when there was something.
    function commit() {
        if (!block.changed)
            return false
        block.saveAsked(block.text)
        return true
    }

    // The cursor in the text, at its end (editing begun by keys).
    function focusText() {
        if (block.field === null)
            return
        block.field.forceActiveFocus()
        block.field.cursorPosition = block.field.length
    }

    // `change` made to the card with these notes kept where they show in `flick`, the
    // card's scrolled body, once `layout` has placed its children again: what the change
    // adds above them, or takes away, scrolls the card by as much. When the notes are
    // below the view, or not shown, the card's top stays where it was.
    function keepPlace(flick, layout, change) {
        if (!flick || !block.visible) {
            change()
            return
        }
        const before = block.mapToItem(flick, 0, 0).y
        const below = before > flick.height
        const top = flick.contentY
        change()
        const settle = () => {
            if (layout && typeof layout.forceLayout === "function")
                layout.forceLayout()
            const room = Math.max(0, flick.contentHeight - flick.height)
            if (below || !block.visible) {
                flick.contentY = Math.min(top, room)
                return
            }
            const now = block.mapToItem(flick, 0, 0).y
            flick.contentY = Math.max(0, Math.min(flick.contentY + now - before, room))
        }
        settle()
        // Once the layouts are placed for the next frame too: a size known only then.
        Qt.callLater(settle)
        settleLater.settle = settle
        settleLater.restart()
    }

    // `keepPlace`'s last look, a frame later.
    Timer {
        id: settleLater

        property var settle: null

        interval: 20
        onTriggered: {
            if (settleLater.settle !== null)
                settleLater.settle()
            settleLater.settle = null
        }
    }

    onEditingChanged: {
        if (block.editing)
            block.begin()
    }
    onMarkdownChanged: {
        if (!block.editing)
            return
        // Nothing typed: the item's notes as they are now. Its save landed: saved.
        if (block.text === block.started)
            block.begin()
        else if (block.text === block.markdown)
            block.started = block.markdown
    }
    Component.onCompleted: {
        if (block.editing)
            block.begin()
    }

    spacing: 4

    // Read: drawn safely, whoever wrote them (an invitation's sender too).
    Description {
        id: read

        objectName: "cardNotesRead"
        visible: !block.editing && block.markdown.trim() !== ""
        Layout.fillWidth: true
        sioul: block.sioul
        theme: block.theme
        window: block.window
        markdown: block.markdown
        onCheck: (line, state) => block.check(line, state)
        onConvert: (line, to) => block.convert(line, to)
    }
    // Written: made while the card is edited.
    Loader {
        id: editor

        active: block.editing
        visible: editor.active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                readonly property alias field: field

                spacing: 4

                // The text as typed, kept as typed: plain text, never Qt's Markdown, which
                // would rewrite characters nobody touched (next/markdown-editor.md).
                TextArea {
                    id: field

                    objectName: "cardNotesField"
                    // A field shows where it is: a border, darker when it has the focus.
                    background: Rectangle {
                        color: block.theme.field
                        radius: block.theme.radius
                        border.color: field.activeFocus ? block.theme.focusEdge : block.theme.edge
                        border.width: field.activeFocus ? 2 : 1
                    }
                    Layout.fillWidth: true
                    // Its own width, not its text's: it wraps on a phone.
                    Layout.preferredWidth: 120
                    Layout.preferredHeight: Math.max(90, implicitHeight)
                    enabled: block.writable
                    placeholderText: block.sioul.text("task-field-notes")
                    wrapMode: TextArea.Wrap
                    font.family: block.theme.readingFamily || font.family
                    font.pixelSize: block.theme.readingSize
                    Accessible.name: block.sioul.text("task-field-notes")

                    TextSpacing {
                        document: field.textDocument
                        spacing: block.theme.readingSpacing
                    }
                    Component.onCompleted: field.text = block.text
                    onTextChanged: block.text = field.text
                    // Left (another field, another card, a click elsewhere): saved.
                    onEditingFinished: block.commit()
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    // A list to tick, in the notes: one more item, its words to type
                    // (docs/tasks.md, "Checklists"): after an item, one more under it;
                    // after words, a blank line first.
                    Button {
                        objectName: "taskAddChecklist"
                        visible: field.enabled
                        flat: true
                        text: "+  " + block.sioul.text("checklist-add")
                        onClicked: {
                            const before = field.text.replace(/\s+$/, "")
                            const afterItem = /(^|\n)\s*([-*+]|\d+[.)])\s+\[[ xX-]\][^\n]*$/.test(before)
                            field.text = before === "" ? "- [ ] " : before + (afterItem ? "\n" : "\n\n") + "- [ ] "
                            field.forceActiveFocus()
                            field.cursorPosition = field.length
                        }
                    }
                    // The card's other fields, in its own form.
                    Button {
                        objectName: "cardNotesMore"
                        visible: block.moreText !== ""
                        flat: true
                        text: block.theme.plain(block.moreText)
                        icon.name: "document-edit"
                        icon.color: block.theme.text
                        onClicked: block.moreAsked()
                    }
                }
            }
        }
    }
}
