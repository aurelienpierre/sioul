// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A form's text entry of several lines, whose words are saved as the keyboard goes elsewhere:
// FormField.qml's rules (`given`, WordsKept.qml), on every text area's own look
// (qml/style/StyleTextArea.qml).

import QtQuick
import QtQuick.Controls.Basic

TextArea {
    id: field

    // The words its form holds, in a list of one (WordsKept.qml).
    property alias given: kept.given
    // Whose words they are, where the field shows one thing after another (WordsKept.qml).
    property alias whose: kept.whose
    readonly property WordsKept kept: WordsKept {
        id: kept

        entry: field
    }

    // What `show` writes is no typing.
    onTextChanged: {
        if (field.activeFocus && !kept.showing)
            kept.typed()
    }
    onEditingFinished: kept.ended()
    onActiveFocusChanged: {
        if (!field.activeFocus)
            kept.ended()
    }
}
