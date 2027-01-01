// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A form's text entry of one line, whose words are saved at their end (Enter, or the keyboard
// gone elsewhere): it shows the words its form holds (`given`), and keeps those being typed, its
// caret and the word a phone's keyboard composes whatever is read again meanwhile (WordsKept.qml):
//
//     FormField {
//         given: [card.agenda.name]
//         onEditingFinished: card.rename(text)
//     }
//
// Its look, its height, its menu, its name for a screen reader and a phone's 44 points are every
// text field's (qml/style/StyleTextField.qml). Several lines: FormArea.qml.

import QtQuick
import QtQuick.Controls.Basic

TextField {
    id: field

    // The words its form holds, in a list of one (WordsKept.qml).
    property alias given: kept.given
    // Whose words they are, where the field shows one thing after another (WordsKept.qml).
    property alias whose: kept.whose
    readonly property WordsKept kept: WordsKept {
        id: kept

        entry: field
    }

    onTextEdited: kept.typed()
    onEditingFinished: kept.ended()
    onActiveFocusChanged: {
        if (!field.activeFocus)
            kept.ended()
    }
}
