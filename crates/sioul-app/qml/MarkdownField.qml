// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One field for Markdown written in place: the text as typed, kept as typed (plain text, never
// Qt's Markdown, which would rewrite characters nobody touched), in the reading font and
// spacing, with the border every field has. Ctrl+Enter (the keypad's Enter too) says the writing
// is finished (`finished`): the field's owner saves and shows the text read, as its « Lire » or
// its Escape does. Enter alone starts a new line. Used by a card's notes (CardNotes.qml) and the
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
        document: field.textDocument
        spacing: field.theme.readingSpacing
    }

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
