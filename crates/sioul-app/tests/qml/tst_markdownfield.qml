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

    TextInput {
        id: before

        activeFocusOnTab: true
    }

    MarkdownField {
        id: field

        theme: testTheme
        width: 300
        height: 120
    }

    TextInput {
        id: after

        activeFocusOnTab: true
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

        // A no-break space nobody touched stays one: the field's own `text` gives it as a space.
        function test_every_character_given_is_kept() {
            const words = "Prix\u00a0: 12\u00a0€\r\nRendez-vous\u202f? \u00ab\u00a0oui\u00a0\u00bb"
            field.show(words)
            compare(field.written(), words, "nothing typed: as given, its line ends too")
            verify(field.text !== words, "what the field itself says")
            field.show("Prix\u00a0: 12\u00a0€\nEncore\u00a0: rien")
            field.insert(field.text.indexOf("Encore"), "Oui. ")
            compare(field.written(), "Prix\u00a0: 12\u00a0€\nOui. Encore\u00a0: rien", "typed in the middle: the rest kept")
            field.remove(field.text.indexOf("Oui"), field.text.indexOf("Encore"))
            compare(field.written(), "Prix\u00a0: 12\u00a0€\nEncore\u00a0: rien")
            field.putAtEnd(field.text.indexOf(" : rien"), ".")
            compare(field.written(), "Prix\u00a0: 12\u00a0€\nEncore.")
            compare(field.cursorPosition, field.length)
            field.show("")
            compare(field.written(), "")
        }

        // Tab leaves the text, both ways, and types nothing.
        function test_tab_leaves_the_text() {
            for (const words of ["", "Words", "- one item, nothing above it", "- one\n\nWords"]) {
                field.text = words
                field.cursorPosition = field.length
                field.forceActiveFocus()
                keyClick(Qt.Key_Tab)
                compare([field.text, after.activeFocus], [words, true])
                field.forceActiveFocus()
                keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
                compare([field.text, before.activeFocus], [words, true])
            }
        }

        // On a list's item, Tab puts it under the item above, once; the next one leaves the text.
        // Shift+Tab takes it out a level. One undo each.
        function test_tab_nests_an_item() {
            const typed = "1. Papers\n2. Forms\n   - One\n- [ ] Call"
            field.text = "1. Papers\n2. Forms\n- One\n- [ ] Call"
            field.cursorPosition = field.text.indexOf("One") + 1
            keyClick(Qt.Key_Tab)
            compare(field.text, typed)
            compare(field.cursorPosition, field.text.indexOf("One") + 1, "the cursor where it was in the words")
            keyClick(Qt.Key_Tab)
            compare([field.text, after.activeFocus], [typed, true], "no deeper than under the one above: left")
            field.forceActiveFocus()
            field.cursorPosition = field.length
            keyClick(Qt.Key_Tab)
            compare(field.text, "1. Papers\n2. Forms\n   - One\n   - [ ] Call")
            keyClick(Qt.Key_Tab)
            compare(field.text, "1. Papers\n2. Forms\n   - One\n     - [ ] Call")
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            compare(field.text, "1. Papers\n2. Forms\n   - One\n   - [ ] Call")
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            compare(field.text, typed)
            field.undo()
            compare(field.text, "1. Papers\n2. Forms\n   - One\n   - [ ] Call")
        }

        // Enter written by a phone's keyboard as a line's end, without a key: the next item too; in words, a line.
        function test_a_line_end_without_a_key() {
            field.show("- [x] milk")
            field.forceActiveFocus()
            field.cursorPosition = field.length
            field.insert(field.length, "\n")
            tryCompare(field, "text", "- [x] milk\n- [ ] ")
            compare(field.cursorPosition, field.length)
            field.insert(field.length, "\n")
            tryCompare(field, "text", "- [x] milk\n", 1000, "an item without words ends the list")
            field.show("words")
            field.cursorPosition = field.length
            field.insert(field.length, "\n")
            wait(20)
            compare(field.text, "words\n")
            // Shown, or changed from elsewhere, it is as given.
            field.show("- a\n")
            wait(20)
            compare(field.written(), "- a\n")
        }

        // A paste that ends with a line's end is no Enter: what is pasted, alone.
        function test_a_line_end_pasted_begins_no_item() {
            for (const words of ["y\n", "\n"]) {
                field.show(words)
                field.forceActiveFocus()
                field.selectAll()
                field.copy()
                for (const way of ["keys", "menu"]) {
                    field.show("- milk")
                    field.select(words === "\n" ? 6 : 5, 6)
                    if (way === "keys")
                        keyClick(Qt.Key_V, Qt.ControlModifier)
                    else
                        field.pasteHere()
                    wait(20)
                    compare(field.text, (words === "\n" ? "- milk" : "- mil") + words, way)
                }
            }
            // Enter is heard again after it.
            field.show("- milk")
            field.cursorPosition = field.length
            field.insert(field.length, "\n")
            tryCompare(field, "text", "- milk\n- ")
        }

        // Each field written in place is this one.
        function test_each_page_that_writes_markdown_uses_it_with_its_bar() {
            for (const name of ["CardNotes.qml", "NotesPage.qml", "EventDialog.qml", "Compose.qml", "SignatureForm.qml", "DayReview.qml", "LetterEditor.qml", "ClientFile.qml", "ClientNoteDialog.qml", "ClientRowDialog.qml"]) {
                const request = new XMLHttpRequest()
                request.open("GET", Qt.resolvedUrl("../../qml/" + name), false)
                request.send()
                verify(request.responseText.indexOf("MarkdownField {") >= 0, name + " writes in the shared field")
                verify(request.responseText.indexOf("MarkdownBar {") >= 0, name + " has its formatting")
            }
        }
    }
}
