// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A form with several fields under a phone's keyboard, its field gone from one to the next: the field
// being typed in is in sight, and its form's buttons with it where both have room (SioulWindow.qml's
// `revealFocus`, SafeDialog.qml; docs/qt-quick.md). The keyboard is stood in for by the window's safe
// area. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"

Item {
    id: root

    width: 100
    height: 100

    Theme {
        id: testTheme

        compact: true
        touch: true
    }
    QtObject {
        id: mock

        property string status: ""

        function papers() { return JSON.stringify({ store: true, problem: "", families: [] }) }
        function text(key) { return key === "qt-locale" ? "en_GB" : key }
        function textWith(key, name, value) { return key + ": " + value }
        function textCounted(key, n) { return key + " " + n }
        function textArgs(key, args) { return key + " " + args }
    }
    Component {
        id: windowMade

        SioulWindow {
            theme: testTheme
            width: 412
            height: 800
            visible: true
        }
    }
    Component { id: medicineMade; MedicineDialog { sioul: mock; theme: testTheme } }
    Component { id: restMade; NeedDayForm { sioul: mock; theme: testTheme } }
    // A form whose scrolling area is laid in its content, as the event's is.
    Component {
        id: laidMade

        SafeDialog {
            id: laid

            property int fields: 7

            title: "An event"
            parent: Overlay.overlay
            width: 500
            modal: true

            ScrollView {
                anchors.fill: parent
                implicitHeight: laidForm.implicitHeight
                contentWidth: availableWidth

                ColumnLayout {
                    id: laidForm

                    width: parent.width

                    Repeater {
                        model: laid.fields

                        TextField { Layout.fillWidth: true }
                    }
                }
            }
            footer: DialogFoot {
                sioul: mock
                theme: testTheme
                mainText: "ui-save"
            }
        }
    }
    // A card whose fields and buttons scroll together, as the forms inside a page or a card do.
    Component {
        id: cardMade

        Flickable {
            id: card

            property alias form: form

            width: parent.width
            height: parent.height - parent.SafeArea.margins.bottom
            contentHeight: form.height + 900
            clip: true

            ColumnLayout {
                id: form

                y: 300
                width: card.width

                Repeater {
                    model: 7

                    TextField { Layout.fillWidth: true }
                }
                RowLayout {
                    Button { text: "ui-save"; highlighted: true }
                    Button { text: "ui-cancel" }
                }
            }
        }
    }

    TestCase {
        name: "CardKeyboard"
        when: windowShown

        function found(item, match) {
            let out = []
            for (const child of item.children) {
                if (match(child))
                    out.push(child)
                out = out.concat(found(child, match))
            }
            return out
        }
        function phone(width, height) {
            const window = createTemporaryObject(windowMade, root, { width: width, height: height })
            window.requestActivate()
            tryVerify(() => window.active)
            return window
        }
        function covered(window, by) {
            window.Overlay.overlay.parent.SafeArea.additionalMargins.bottom = by
        }
        // Whole between `top` and `bottom` of the window.
        function inside(window, item, top, bottom) {
            const at = item.mapToItem(window.Overlay.overlay, 0, 0).y
            return item.visible && at >= top - 0.5 && at + item.height <= bottom + 0.5
        }

        function opened(window, form) {
            const dialog = createTemporaryObject(form === "medicine" ? medicineMade : restMade, window.contentItem)
            if (form === "medicine")
                dialog.edit(null, [], { meals: [] })
            else
                dialog.edit("add", { title: "Monday", today: false, date: "2026-12-21" }, null)
            tryVerify(() => dialog.opened)
            return dialog
        }

        function test_a_dialog_s_field_and_buttons_data() {
            return [
                { tag: "a medicine", form: "medicine", width: 412, height: 800, up: [330, 280, 400], foot: true },
                { tag: "a rest", form: "rest", width: 412, height: 800, up: [330, 280, 400], foot: true },
                { tag: "a medicine, a small phone", form: "medicine", width: 360, height: 640, up: [300, 380], foot: true },
                { tag: "a medicine, a phone held sideways", form: "medicine", width: 800, height: 412, up: [230], foot: true },
                { tag: "a rest, a phone held sideways", form: "rest", width: 800, height: 412, up: [230], foot: true },
                { tag: "a medicine, no room for both", form: "medicine", width: 800, height: 360, up: [240], foot: false },
                { tag: "a rest, no room for both", form: "rest", width: 800, height: 360, up: [240], foot: false }
            ]
        }
        function test_a_dialog_s_field_and_buttons(row) {
            const window = phone(row.width, row.height)
            const dialog = opened(window, row.form)
            const save = found(dialog.footer, i => i.text === "ui-save")[0]
            const fields = found(dialog.contentItem, i => i.visible && i instanceof TextField)
            verify(fields.length >= 3)
            for (const up of row.up) {
                covered(window, up)
                for (const field of fields) {
                    field.forceActiveFocus()
                    wait(80)
                    const view = dialog.contentItem.mapToItem(window.Overlay.overlay, 0, 0).y
                    verify(inside(window, field, view, view + dialog.contentItem.height), up + ": its field in sight")
                    compare(inside(window, save, 0, window.height - up), row.foot, up + ": its buttons above the keyboard")
                }
            }
            // The keyboard away: the title and the buttons are back.
            covered(window, 0)
            tryVerify(() => inside(window, save, 0, window.height) && dialog.header.visible)
        }

        // No room for both: the buttons come as the form is scrolled to its end, and go with the next field.
        function test_the_buttons_are_one_scroll_away() {
            const window = phone(800, 360)
            const dialog = opened(window, "rest")
            const save = found(dialog.footer, i => i.text === "ui-save")[0]
            const fields = found(dialog.contentItem, i => i.visible && i instanceof TextField)
            covered(window, 240)
            fields[0].forceActiveFocus()
            tryVerify(() => !save.visible)
            wait(150)
            // Dragged up by a finger, as far as it goes.
            const form = dialog.contentItem
            const touch = touchEvent(form)
            touch.press(0, form, 10, 70).commit()
            for (let y = 60; y > -240; y -= 10) {
                touch.move(0, form, 10, y).commit()
                wait(5)
            }
            touch.release(0, form, 10, -240).commit()
            tryVerify(() => inside(window, save, 0, window.height - 240), 5000)
            fields[1].forceActiveFocus()
            tryVerify(() => !save.visible)
        }

        // The event's shape: its buttons give way too; a form of one field keeps them, as no drag
        // would bring them back.
        function test_a_form_laid_in_its_content() {
            const window = phone(800, 360)
            covered(window, 0)
            for (const [count, foot] of [[7, false], [1, true]]) {
                const dialog = createTemporaryObject(laidMade, window.contentItem, { fields: count })
                dialog.open()
                tryVerify(() => dialog.opened)
                const save = found(dialog.footer, i => i.text === "ui-save")[0]
                const field = found(dialog.contentItem, i => i.visible && i instanceof TextField)[0]
                covered(window, 240)
                field.forceActiveFocus()
                wait(200)
                compare(save.visible, foot, count + " fields")
                if (!foot) {
                    const view = dialog.contentItem.mapToItem(window.Overlay.overlay, 0, 0).y
                    verify(inside(window, field, view, view + dialog.contentItem.height), "its field whole")
                }
                covered(window, 0)
                tryVerify(() => save.visible)
                dialog.close()
                tryVerify(() => !dialog.visible)
            }
        }

        // The buttons scroll with the fields: brought in sight with the field where both hold, the field
        // alone where they do not; nothing more moves with no keyboard.
        function test_buttons_that_scroll_with_the_fields() {
            const window = phone(412, 800)
            const card = createTemporaryObject(cardMade, window.contentItem)
            const fields = found(card.form, i => i instanceof TextField)
            const save = found(card.form, i => i.text === "ui-save")[0]
            card.contentY = 60
            fields[0].forceActiveFocus()
            wait(80)
            compare(card.contentY, 60, "no keyboard: nothing moves")
            covered(window, 330)
            for (const field of fields) {
                field.forceActiveFocus()
                wait(120)
                verify(inside(window, field, 0, 470) && inside(window, save, 0, 470), "both above the keyboard")
            }
            covered(window, 600)
            fields[1].forceActiveFocus()
            tryVerify(() => inside(window, fields[1], 0, 200), 1000, "the field wins")
            verify(!inside(window, save, 0, 200))
        }
    }
}
