// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The field being typed in stays in sight as a phone's keyboard comes up
// (SioulWindow.qml, `coveredBelow`; docs/android.md): the focus comes first,
// the keyboard after it, which makes the page shorter over the field. The
// keyboard is stood in for by the window's safe area. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 100
    height: 100

    Theme {
        id: testTheme
    }

    Component {
        id: windowComponent

        SioulWindow {
            id: shown

            property alias flick: flick
            property alias first: first
            property alias field: field
            property alias area: area

            theme: testTheme
            width: 412
            height: 800
            visible: true

            Flickable {
                id: flick

                width: parent.width
                height: parent.height - shown.contentItem.SafeArea.margins.bottom
                contentHeight: 1600

                TextField {
                    id: first

                    y: 40
                }
                TextField {
                    id: field

                    y: 700
                }
                TextArea {
                    id: area

                    y: 760
                    height: 620
                    text: "line\n".repeat(30)
                }
            }
        }
    }

    TestCase {
        name: "Keyboard"
        when: windowShown

        function test_the_field_is_in_sight_once_the_keyboard_is_up() {
            const shown = createTemporaryObject(windowComponent, root)
            shown.requestActivate()
            tryVerify(() => shown.active)
            const bottom = () => shown.field.mapToItem(shown.flick, 0, shown.field.height).y
            shown.field.forceActiveFocus()
            wait(100)
            compare(shown.flick.contentY, 0, "it shows already")
            shown.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = 350
            tryVerify(() => bottom() <= shown.flick.height, 1000, "above the keyboard: " + bottom() + " of " + shown.flick.height)
            verify(shown.flick.contentY > 0)
            // The keyboard down again: the page stays where it is.
            const at = shown.flick.contentY
            shown.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = 0
            wait(150)
            compare(shown.flick.contentY, at)
            // A field in sight already: nothing moves.
            shown.flick.contentY = 0
            shown.first.forceActiveFocus()
            wait(50)
            shown.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = 350
            wait(150)
            compare(shown.flick.contentY, 0, "a field in sight moves nothing")
        }

        // The page scrolled away from the field, to read, then the keyboard put away: the page
        // stays where it is.
        function test_the_keyboard_put_away_moves_nothing() {
            const shown = createTemporaryObject(windowComponent, root)
            shown.requestActivate()
            tryVerify(() => shown.active)
            shown.first.forceActiveFocus()
            shown.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = 350
            wait(150)
            shown.flick.contentY = 600
            for (const covered of [300, 0]) {
                shown.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = covered
                wait(150)
                compare(shown.flick.contentY, 600, "covered by " + covered)
            }
        }

        // A text taller than the room the keyboard leaves: the line being typed is in sight.
        function test_the_line_typed_in_a_tall_text_is_in_sight() {
            const shown = createTemporaryObject(windowComponent, root)
            shown.requestActivate()
            tryVerify(() => shown.active)
            const caret = () => shown.area.mapToItem(shown.flick, 0, shown.area.cursorRectangle.y + shown.area.cursorRectangle.height).y
            shown.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = 350
            shown.area.cursorPosition = shown.area.length
            shown.area.forceActiveFocus()
            tryVerify(() => shown.flick.contentY > 0 && caret() <= shown.flick.height, 1000, "the last line: " + caret() + " of " + shown.flick.height)
            const at = shown.flick.contentY
            shown.revealFocus()
            compare(shown.flick.contentY, at, "in sight already")
            shown.area.cursorPosition = 0
            shown.revealFocus()
            verify(caret() > 0 && caret() <= shown.flick.height, "the first line: " + caret())
            // Only read: it stays where it was scrolled.
            shown.area.readOnly = true
            shown.flick.contentY = 900
            shown.revealFocus()
            compare(shown.flick.contentY, 900)
        }

        // A long text scrolled away from its caret, to read: it stays there when the focus comes
        // back to it, from a pop-up or another window.
        function test_a_long_text_stays_where_it_was_scrolled() {
            const shown = createTemporaryObject(windowComponent, root)
            shown.requestActivate()
            tryVerify(() => shown.active)
            shown.area.height = 820
            shown.area.cursorPosition = shown.area.length
            shown.area.forceActiveFocus()
            wait(50)
            shown.flick.contentY = 0
            shown.first.forceActiveFocus()
            shown.area.forceActiveFocus()
            wait(50)
            compare(shown.flick.contentY, 0)
        }

        // The phone turned with its keyboard up: the field is in sight in what room is left.
        function test_the_phone_turned_keeps_the_field_in_sight() {
            const shown = createTemporaryObject(windowComponent, root)
            shown.requestActivate()
            tryVerify(() => shown.active)
            const margins = shown.Overlay.overlay.parent.SafeArea.additionalMargins
            const bottom = () => shown.field.mapToItem(shown.flick, 0, shown.field.height).y
            shown.field.y = 400
            shown.field.forceActiveFocus()
            margins.bottom = 350
            wait(150)
            shown.height = 412
            margins.bottom = 220
            tryVerify(() => bottom() > 0 && bottom() <= shown.flick.height, 1000, bottom() + " of " + shown.flick.height)
        }
    }
}
