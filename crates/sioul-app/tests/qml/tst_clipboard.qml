// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Cut, copy and paste from the keyboard in every field Sioul draws (Sioul's
// overrides of the Basic style, qml/style/, and Basic's own), in a window of
// Sioul's (its `theme`, so that the fields' menu is wired as in the window),
// in a modal card (a SafePopup holding a Panel, as the cards and dialogs over
// the window are) and in a popover (a Popup that is not modal): text typed,
// selected, Ctrl+C, another field, Ctrl+V, the text there; Ctrl+X takes it
// out of the first. The same with the system's own sequences (StandardKey).
// The window's own shortcuts on the editing keys (a card's paste of a
// picture, CodeScan.qml; a PDF's copy of its selection, PdfView.qml), made
// here as the window makes them, enabled, never take the keys from a field
// that has the focus, read only or not: they act only when no field has it.
// Run by tools/qml-test.sh; CI runs it on Linux, Windows and macOS, on
// Windows a second time on the system's own clipboard
// (QML_TEST_PLATFORM=windows).

import QtQuick
import QtQuick.Controls.Basic as Basic
import QtTest
import "../../qml"
import "../../qml/style"

Item {
    id: root

    width: 400
    height: 300

    Theme {
        id: light

        readonly property string chosen: ""
    }

    // A window of Sioul's stands in: its `theme` is what the fields read.
    Window {
        id: sioulWindow

        readonly property var theme: light
        // What the window's own shortcuts did (EditingShortcut.qml).
        property var acted: []

        width: 700
        height: 700
        visible: true
        title: "Clipboard"

        Column {
            spacing: 8

            StyleTextField {
                id: styleOne

                objectName: "styleOne"
                width: 300
            }
            StyleTextField {
                id: styleTwo

                objectName: "styleTwo"
                width: 300
            }
            Basic.TextField {
                id: basicOne

                objectName: "basicOne"
                width: 300
            }
            StyleTextArea {
                id: area

                objectName: "area"
                width: 300
                height: 80
            }
            // Read only, as the recovery code shown to be copied.
            StyleTextField {
                id: readOnly

                objectName: "readOnly"
                width: 300
                readOnly: true
                text: "ABCD-EFGH-IJKL"
            }
            // A button holds the focus: no field has it.
            Basic.Button {
                id: button

                text: "Nothing to type in"
            }
        }

        // The window's own: a card's paste of a picture, a PDF's copy of its selection.
        EditingShortcut {
            id: pasteAPicture

            wanted: windowShortcuts.checked
            sequences: [StandardKey.Paste]
            onActivated: sioulWindow.acted = sioulWindow.acted.concat(["paste"])
        }
        EditingShortcut {
            id: copyASelection

            wanted: windowShortcuts.checked
            sequences: [StandardKey.Copy]
            onActivated: sioulWindow.acted = sioulWindow.acted.concat(["copy"])
        }
        EditingShortcut {
            id: cutSomething

            wanted: windowShortcuts.checked
            sequences: [StandardKey.Cut]
            onActivated: sioulWindow.acted = sioulWindow.acted.concat(["cut"])
        }
        QtObject {
            id: windowShortcuts

            property bool checked: false
        }

        // A modal card over the window, as every card and dialog.
        SafePopup {
            id: card

            parent: Basic.Overlay.overlay
            modal: true
            x: 20
            y: 300
            width: 360
            height: 200

            Panel {
                theme: light
                anchors.fill: parent

                Column {
                    spacing: 8

                    StyleTextField {
                        id: cardOne

                        objectName: "cardOne"
                        width: 300
                    }
                    StyleTextField {
                        id: cardTwo

                        objectName: "cardTwo"
                        width: 300
                    }
                }
            }
        }

        // A popover: a popup that is not modal, beside what opened it.
        Basic.Popup {
            id: popover

            parent: Basic.Overlay.overlay
            x: 380
            y: 20
            width: 300
            height: 160
            focus: true

            Column {
                spacing: 8

                StyleTextField {
                    id: popOne

                    objectName: "popOne"
                    width: 260
                }
                Basic.TextField {
                    id: popTwo

                    objectName: "popTwo"
                    width: 260
                }
            }
        }
    }

    TestCase {
        name: "Clipboard"
        when: windowShown

        function init() {
            card.close()
            popover.close()
            windowShortcuts.checked = false
            sioulWindow.acted = []
            for (const field of [styleOne, styleTwo, basicOne, area, cardOne, cardTwo, popOne, popTwo])
                field.clear()
            sioulWindow.requestActivate()
            tryVerify(() => sioulWindow.active, 5000, "the window is active, the keys go there")
        }

        // The text typed in `from`, selected and copied (or cut), pasted in `to`.
        function copyThenPaste(from, to, words, cut, keys) {
            from.forceActiveFocus()
            tryCompare(sioulWindow, "activeFocusItem", from, 2000, "the focus in the first field")
            from.text = words
            from.selectAll()
            compare(from.selectedText, words, "selected")
            if (keys === "standard")
                keySequence(cut ? StandardKey.Cut : StandardKey.Copy)
            else
                keyClick(cut ? Qt.Key_X : Qt.Key_C, Qt.ControlModifier)
            compare(from.text, cut ? "" : words, cut ? "cut takes the text out" : "copy leaves the text")
            to.forceActiveFocus()
            tryCompare(sioulWindow, "activeFocusItem", to, 2000, "the focus in the second field")
            to.clear()
            if (keys === "standard")
                keySequence(StandardKey.Paste)
            else
                keyClick(Qt.Key_V, Qt.ControlModifier)
            tryCompare(to, "text", words, 2000, "the text pasted in " + to.objectName)
        }

        function pairs() {
            return [
                { tag: "Sioul's field to Sioul's", from: "styleOne", to: "styleTwo" },
                { tag: "Sioul's field to Basic's", from: "styleOne", to: "basicOne" },
                { tag: "Basic's field to a text area", from: "basicOne", to: "area" },
                { tag: "a text area to Sioul's field", from: "area", to: "styleTwo" }
            ]
        }

        function fieldNamed(name) {
            return ({ styleOne: styleOne, styleTwo: styleTwo, basicOne: basicOne, area: area, cardOne: cardOne, cardTwo: cardTwo, popOne: popOne, popTwo: popTwo })[name]
        }

        function test_window_ctrl_keys_data() { return pairs() }
        function test_window_ctrl_keys(data) {
            copyThenPaste(fieldNamed(data.from), fieldNamed(data.to), "Rue des Exemples", false, "ctrl")
            copyThenPaste(fieldNamed(data.to), fieldNamed(data.from), "Exempleville", true, "ctrl")
        }

        function test_window_standard_keys_data() { return pairs() }
        function test_window_standard_keys(data) {
            copyThenPaste(fieldNamed(data.from), fieldNamed(data.to), "Rue des Exemples", false, "standard")
            copyThenPaste(fieldNamed(data.to), fieldNamed(data.from), "Exempleville", true, "standard")
        }

        function test_modal_card() {
            card.open()
            tryVerify(() => card.opened)
            copyThenPaste(cardOne, cardTwo, "Rue des Exemples", false, "ctrl")
            copyThenPaste(cardTwo, cardOne, "Exempleville", true, "ctrl")
        }

        function test_popover() {
            popover.open()
            tryVerify(() => popover.opened)
            copyThenPaste(popOne, popTwo, "Rue des Exemples", false, "ctrl")
            copyThenPaste(popTwo, popOne, "Exempleville", true, "ctrl")
        }

        // The window's shortcuts on the editing keys, enabled, leave a focused field its keys.
        function test_window_shortcuts_leave_fields_their_keys() {
            windowShortcuts.checked = true
            copyThenPaste(styleOne, styleTwo, "Rue des Exemples", false, "ctrl")
            copyThenPaste(styleTwo, styleOne, "Exempleville", true, "ctrl")
            card.open()
            tryVerify(() => card.opened)
            copyThenPaste(cardOne, cardTwo, "Rue des Exemples", false, "ctrl")
            card.close()
            compare(sioulWindow.acted, [], "no window shortcut took a field's keys")
        }

        // A read-only field (a code shown to be copied) keeps Ctrl+C too.
        function test_read_only_field_copies() {
            windowShortcuts.checked = true
            readOnly.forceActiveFocus()
            tryCompare(sioulWindow, "activeFocusItem", readOnly, 2000)
            readOnly.selectAll()
            keyClick(Qt.Key_C, Qt.ControlModifier)
            styleTwo.forceActiveFocus()
            tryCompare(sioulWindow, "activeFocusItem", styleTwo, 2000)
            keyClick(Qt.Key_V, Qt.ControlModifier)
            tryCompare(styleTwo, "text", "ABCD-EFGH-IJKL", 2000, "the read-only field's text copied")
            compare(sioulWindow.acted, [], "no window shortcut took the read-only field's keys")
        }

        // No field has the focus: the window's shortcuts act.
        function test_window_shortcuts_act_without_a_field() {
            windowShortcuts.checked = true
            button.forceActiveFocus()
            tryCompare(sioulWindow, "activeFocusItem", button, 2000)
            keyClick(Qt.Key_V, Qt.ControlModifier)
            keyClick(Qt.Key_C, Qt.ControlModifier)
            compare(sioulWindow.acted, ["paste", "copy"], "the window's shortcuts acted")
        }

        // The fields' menu (FieldMenu.qml), made at a right click, leaves the keys as they were.
        function test_after_the_fields_menu() {
            mouseClick(styleOne, 10, 10, Qt.RightButton)
            wait(100)
            keyClick(Qt.Key_Escape)
            copyThenPaste(styleOne, styleTwo, "Rue des Exemples", false, "ctrl")
            copyThenPaste(styleTwo, styleOne, "Exempleville", true, "ctrl")
        }
    }
}
