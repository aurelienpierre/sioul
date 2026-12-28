// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The shared Markdown field (MarkdownField.qml; the keyboard's design, §6): Ctrl+Enter, and
// Ctrl with the keypad's Enter, say the writing is finished, the text left as typed; Enter alone
// starts a new line and finishes nothing. A card's notes (CardNotes.qml) and the Notes page's
// editor (NotesPage.qml) are made of it. Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 400
    height: 300

    Theme {
        id: testTheme
    }

    MarkdownField {
        id: field

        theme: testTheme
        width: 300
        height: 120
    }

    SignalSpy {
        id: finished

        target: field
        signalName: "finished"
    }

    TestCase {
        name: "MarkdownField"
        when: windowShown

        function init() {
            field.text = ""
            finished.clear()
            field.forceActiveFocus()
        }

        function test_ctrl_enter_finishes_and_enter_starts_a_line() {
            keyClick(Qt.Key_A)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_B)
            compare(field.text, "a\nb", "Enter alone: a new line")
            compare(finished.count, 0, "nothing finished")
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(finished.count, 1, "Ctrl+Enter: finished")
            compare(field.text, "a\nb", "the text as typed, no line added")
            keyClick(Qt.Key_Enter, Qt.ControlModifier | Qt.KeypadModifier)
            compare(finished.count, 2, "the keypad's Enter too")
            compare(field.text, "a\nb")
        }

        // Each field written in place is this one.
        function test_card_notes_and_the_notes_page_use_it() {
            for (const name of ["CardNotes.qml", "NotesPage.qml"]) {
                const request = new XMLHttpRequest()
                request.open("GET", Qt.resolvedUrl("../../qml/" + name), false)
                request.send()
                verify(request.responseText.indexOf("MarkdownField {") >= 0, name + " writes in the shared field")
            }
        }
    }
}
