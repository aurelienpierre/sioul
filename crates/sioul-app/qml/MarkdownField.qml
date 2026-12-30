// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One field for Markdown written in place: the text as typed, kept as typed (plain text, never
// Qt's Markdown, which would rewrite characters nobody touched; given by `show` and read by
// `written`, since `text` gives a no-break space back as a space), in the reading font and
// spacing, with the border every field has. Ctrl+Enter (the keypad's Enter too) says the writing
// is finished (`finished`): the field's owner saves and shows the text read, as its « Lire » or
// its Escape does. Enter alone starts a new line. Tab on an item of a list puts it one level in,
// under the item above, Shift+Tab one level out; anywhere else, or where the item can go no
// further, they go to the next field and the one before. Used by a card's notes (CardNotes.qml) and the
// Notes page's editor (NotesPage.qml).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import com.aurelienpierre.sioul

TextArea {
    id: field

    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The family when the reading settings name none: the window's, or a fixed width one.
    property string family: field.theme.windowFamily || Application.font.family

    // The text given (`show`), and as the field first gave it back.
    property string given: ""
    property string shownAs: ""
    property bool showing: false

    // The field's text from now on: what `written` answers until something is typed.
    function show(words: string) {
        field.showing = true
        field.given = words
        field.text = words
        field.shownAs = reading.written(field, words)
        field.showing = false
    }

    // What is written, every character of it as it was given or typed.
    function written(): string {
        if (field.showing)
            return field.given
        const now = reading.written(field, field.given)
        return now === field.shownAs ? field.given : now
    }

    // The text from `start` on replaced by `words`, as one step of its undo.
    function putAtEnd(start: int, words: string) {
        reading.replace(field, start, field.length, words)
        field.cursorPosition = field.length
    }

    // Ctrl+Enter: the writing finished, to be shown read.
    signal finished

    wrapMode: TextArea.Wrap
    font.family: field.theme.readingFamily || field.family
    font.pixelSize: field.theme.readingSize
    // A field shows where it is: a border, darker when it has the focus.
    background: Rectangle {
        color: field.theme.field
        radius: field.theme.radius
        border.color: field.activeFocus ? field.theme.focusEdge : field.theme.edge
        border.width: field.activeFocus ? 2 : 1
    }

    TextSpacing {
        id: reading

        document: field.textDocument
        spacing: field.theme.readingSpacing
    }

    // Its Tab is its own: StyleTextArea.qml leaves it alone.
    readonly property bool ownTab: true

    // The list's item a line writes: {indent, marker} in characters ("- " is 2, "10. " is 4); null for any other.
    function itemOf(line) {
        const read = /^( *)((?:[-*+]|\d{1,9}[.)]) +)/.exec(line)
        return read ? { indent: read[1].length, marker: read[2].length } : null
    }

    // The item the cursor is in, one level in or out; false when there is none, or nowhere for it to go.
    function nest(inward): bool {
        if (field.readOnly || field.selectedText !== "")
            return false
        const start = field.text.lastIndexOf("\n", field.cursorPosition - 1) + 1
        const end = field.text.indexOf("\n", start)
        const item = field.itemOf(field.text.slice(start, end < 0 ? field.text.length : end))
        if (!item)
            return false
        // The items above it in the same list, the nearest first.
        const above = []
        for (const line of field.text.slice(0, start).split("\n").slice(0, -1).reverse()) {
            const read = field.itemOf(line)
            if (read)
                above.push(read)
            else if (line.trim() === "" || !line.startsWith(" "))
                break
        }
        if (inward) {
            // Under the nearest item of its own level or of one further out.
            const parent = above.find(a => a.indent <= item.indent)
            const to = parent ? parent.indent + parent.marker : 0
            if (to <= item.indent)
                return false
            field.insert(start, " ".repeat(to - item.indent))
            return true
        }
        if (item.indent === 0)
            return false
        const outer = above.find(a => a.indent < item.indent)
        field.remove(start, start + item.indent - (outer ? outer.indent : 0))
        return true
    }

    function tabPressed(forward, event) {
        event.accepted = true
        if (field.nest(forward))
            return
        const next = field.nextItemInFocusChain(forward)
        if (next && next !== field)
            next.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason)
    }
    Keys.onTabPressed: event => field.tabPressed(true, event)
    Keys.onBacktabPressed: event => field.tabPressed(false, event)

    // The key is this field's before any shortcut's: in a dialog, it finishes the writing, never the dialog.
    Keys.onShortcutOverride: event => {
        if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && (event.modifiers & Qt.ControlModifier))
            event.accepted = true
    }
    Keys.onPressed: event => {
        if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && (event.modifiers & Qt.ControlModifier)) {
            field.finished()
            event.accepted = true
        }
    }
}
