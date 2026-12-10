// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A shortcut of Sioul's own on one of the editing keys (Copy, Cut, Paste,
// Select all: a card's paste of a picture, CodeScan.qml; a PDF's copy of its
// selection, PdfView.qml). It acts only while it is shown and no field has
// the keyboard: a field or a text area with the focus keeps the key, read
// only or not. Qt's own fields keep Ctrl+C, Ctrl+X and Ctrl+V from a window's
// shortcuts while they can be typed in, but a read-only field (a recovery
// code shown to be copied) lets them through, and a shortcut enabled there
// took Ctrl+C from it. No shortcut of the window holds an editing key any
// other way (docs/qt-quick.md, "The editing keys").

import QtQuick

Item {
    id: editing

    // Whether the shortcut is wanted now, as a Shortcut's `enabled` says it.
    property bool wanted: true
    property var sequences: []
    // A field or a text area holds the keyboard: anything with a cursor that pastes.
    readonly property var focused: editing.Window.activeFocusItem
    readonly property bool fieldHasKeys: editing.focused !== null && editing.focused !== undefined
                                         && editing.focused.cursorPosition !== undefined && typeof editing.focused.paste === "function"

    signal activated

    Shortcut {
        enabled: editing.wanted && editing.visible && !editing.fieldHasKeys
        sequences: editing.sequences
        onActivated: editing.activated()
    }
}
