// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The menu of every field you type in, or select in (Theme.qml's
// `fieldMenuFor`, made by qml/style/'s fields at the first right click or
// long press): Cut, Copy, Paste, Select all, in Sioul's words, whatever the
// Qt version (Qt's own menu came with 6.10 and 6.11 only, in Qt's words,
// and a window without Sioul's theme, the screen before the window, had
// none: the field report of 8 December 2026). What cannot be done is shown
// greyed: nothing to cut or copy without a selection, a password's text
// never copied or cut, nothing changed in a field that is read only.
// Kept inside the window's safe area as every menu is (SioulMenu.qml): above
// a phone's keyboard, which is up for a field being typed in, and as it comes.

import QtQuick
import QtQuick.Controls.Basic

SioulMenu {
    id: menu

    // The field (a TextField or a TextArea, or anything with their editing calls).
    required property var field
    // The words, from the window's theme (`fieldWords`).
    property var words: ({ cut: "Cut", copy: "Copy", paste: "Paste", selectAll: "Select all" })

    // Words drawn as plain text (Theme.qml's `plain`: a word joiner after each "<").
    function plain(words) {
        return String(words).replace(/</g, "<\u2060")
    }

    readonly property bool hidden: menu.field.echoMode !== undefined && menu.field.echoMode !== TextInput.Normal
    readonly property bool selected: (menu.field.selectedText || "") !== ""

    MenuItem {
        objectName: "fieldMenuCut"
        text: menu.plain(menu.words.cut)
        enabled: menu.selected && !menu.field.readOnly && !menu.hidden
        onTriggered: menu.field.cut()
    }
    MenuItem {
        objectName: "fieldMenuCopy"
        text: menu.plain(menu.words.copy)
        enabled: menu.selected && !menu.hidden
        // A field with a copy of its own (RecoveryCode.qml: marked sensitive).
        onTriggered: typeof menu.field.copyHere === "function" ? menu.field.copyHere() : menu.field.copy()
    }
    MenuItem {
        objectName: "fieldMenuPaste"
        text: menu.plain(menu.words.paste)
        enabled: !menu.field.readOnly && menu.field.canPaste !== false
        // A field with a paste of its own (Compose.qml: formatted text as Markdown).
        onTriggered: typeof menu.field.pasteHere === "function" ? menu.field.pasteHere() : menu.field.paste()
    }
    MenuItem {
        objectName: "fieldMenuSelectAll"
        text: menu.plain(menu.words.selectAll)
        enabled: (menu.field.length || 0) > 0
        onTriggered: menu.field.selectAll()
    }
}
