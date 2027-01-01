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
    }
}
