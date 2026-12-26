// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A card's notes, in Markdown, read or written in the same place (a task's:
// docs/qt-quick.md, "Reading and editing a card in place"; taken from the
// branch card-edit-toggle into the light cards, 15 December 2026). Read,
// they are drawn (Description.qml), their boxes ticked where the card allows
// it, and a double tap outside a box or a link asks to write them
// (`editAsked`); written, they are the text as written, in the reading font,
// with "Add a list to tick" and "Back to reading" under it. The field is
// made only while the notes are written: a card read keeps its objects few.
// The Markdown editor's bar (one field for every Markdown text,
// next/markdown-editor.md) goes here.
//
// While they are written the text is the block's own: a reading of the item
// meanwhile (another device, an agent, a tick) follows into it only while
// nothing was typed, and never types over what was. What was typed is given
// to the card to save (`saveAsked`) when the field is left, when Escape or
// "Back to reading" ends the writing (`doneAsked`), and when the card asks
// (`commit`: it goes to another thing, or closes); the card's save gives the
// item those notes, and the block knows they are saved when the item says
// them (`markdown`).
//
//     CardNotes {
//         sioul: card.sioul
//         theme: card.theme
//         window: card.window
//         markdown: card.notes
//         editing: card.editing
//         onSaveAsked: text => card.saveNotes(text)
//         onEditAsked: card.editing = true
//         onDoneAsked: card.editing = false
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
    // The notes the text started from: what the item held when editing began, or last saved.
    property string started: ""
    // The text as typed (the field's, kept here so that the field can come and go).
    property string text: ""
    // The field shows the item's notes: set once they are in it (`begin`, the field made). Until
    // then nothing typed is ever saved, so that a field that came up empty never writes over the
    // notes (16 December 2026: a double tap opened an empty field, and its save wiped a task's).
    property bool loaded: false
    // Something typed that the item does not hold yet.
    readonly property bool changed: block.editing && block.loaded && block.text !== block.started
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
    // Writing them asked (a double tap on them, read).
    signal editAsked
    // Writing them ended (Escape, "Back to reading"): what was typed is given to save first.
    signal doneAsked

    // The text given the item's notes: editing begins, or nothing was typed since. The field,
    // made by the Loader before or after this runs, is given them either way (`fill`).
    function begin() {
        block.started = block.markdown
        block.text = block.markdown
        block.fill()
    }

    // The field given the text, once it exists: loaded from then on.
    function fill() {
        const field = editor.item ? editor.item.field : null
        if (field === null)
            return
        if (field.text !== block.text)
            field.text = block.text
        block.loaded = field.text === block.text
    }

    // What was typed, given to the card to save now: true when there was something. Never
    // while the field did not show the notes; emptied by the person, it says so (`cleared`).
    function commit() {
        if (!block.changed)
            return false
        block.saveAsked(block.text)
        return true
    }

    // The person emptied notes that had words: a clearing on purpose, which the card's save says.
    readonly property bool cleared: block.loaded && block.text.trim() === "" && block.started.trim() !== ""

    // The cursor in the text, at its end (editing begun by keys).
    function focusText() {
        if (block.field === null)
            return
        block.field.forceActiveFocus()
        block.field.cursorPosition = block.field.length
    }

    // The line being typed kept in sight in the card's scrolling area, the nearest Flickable
    // around the notes (16b, 22 December 2026: the field grew below the card's fold and the
    // card stayed where it was, so that only its first three lines were ever seen). Never
    // above 0; past the end the card's own content catches up as its layout grows.
    function followCursor() {
        const field = block.field
        if (field === null || !field.activeFocus || !block.editing)
            return
        let flick = null
        for (let item = block.parent; item !== null && flick === null; item = item.parent)
            if (item.contentY !== undefined && item.contentItem !== undefined && item.flicking !== undefined)
                flick = item
        if (flick === null || flick.height <= 0)
            return
        const caret = field.cursorRectangle
        const top = field.mapToItem(flick.contentItem, caret.x, caret.y).y
        const bottom = top + caret.height
        const air = 12
        if (top - air < flick.contentY)
            flick.contentY = Math.max(0, top - air)
        else if (bottom + air > flick.contentY + flick.height)
            flick.contentY = Math.max(0, bottom + air - flick.height)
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
        // The field goes with the writing; made again, it loads the notes again.
        if (!block.editing)
            block.loaded = false
        else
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
        // A double tap outside a box or a link: written in place.
        onPlainDoubleTap: {
            if (block.writable)
                block.editAsked()
        }
    }
    // Written in place, said in words (the word of 16 December 2026: no explicit way to edit the
    // notes): « Modifier les notes », after them; Enter or F2 on the focused notes too.
    // Bare: its icon and its words, no frame.
    BareButton {
        objectName: "cardNotesEdit"
        visible: !block.editing && block.writable && block.markdown.trim() !== ""
        Layout.alignment: Qt.AlignRight
        icon.name: "document-edit"
        text: block.sioul.text("card-notes-edit")
        Accessible.name: text
        onClicked: block.editAsked()
    }
    Keys.onPressed: event => {
        if (!block.editing && block.writable && (event.key === Qt.Key_F2 || event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) {
            block.editAsked()
            event.accepted = true
        }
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
                    font.family: block.theme.readingFamily || block.theme.windowFamily || Qt.application.font.family
                    font.pixelSize: block.theme.readingSize
                    Accessible.name: block.sioul.text("task-field-notes")

                    TextSpacing {
                        document: field.textDocument
                        spacing: block.theme.readingSpacing
                    }
                    // Its text the item's notes, whichever of this and `begin` comes first.
                    Component.onCompleted: {
                        if (!block.loaded)
                            block.started = block.markdown
                        block.text = block.loaded ? block.text : block.markdown
                        field.text = block.text
                        block.loaded = true
                    }
                    onTextChanged: block.text = field.text
                    // The line typed in sight, once the card has laid out the field's new height.
                    onCursorRectangleChanged: Qt.callLater(block.followCursor)
                    onHeightChanged: Qt.callLater(block.followCursor)
                    // Left (another field, another card, a click elsewhere): saved.
                    onEditingFinished: block.commit()
                    // Escape ends the writing, saved; the next one closes the card.
                    Keys.onEscapePressed: event => {
                        block.commit()
                        block.doneAsked()
                        event.accepted = true
                    }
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
                    // Back to reading, what was typed saved.
                    Button {
                        objectName: "cardNotesBack"
                        flat: true
                        text: block.sioul.text("card-notes-read")
                        onClicked: {
                            block.commit()
                            block.doneAsked()
                        }
                    }
                }
            }
        }
    }
}
