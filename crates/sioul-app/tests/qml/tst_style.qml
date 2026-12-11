// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Fields and buttons that stand out (Theme.qml's `field`, `edge`,
// `focusEdge` and `chosenTint`, and Sioul's overrides of the Basic style in
// qml/style/, which cpp/style.cpp gives in place of Basic's own;
// BareButton.qml). In both themes: the text on a field reads at 4.5:1 or
// better, its placeholder too; the field's fill is not the cards'; the edge
// stands at 3:1 or more against the field, the cards, the page and a filled
// button; the focused field's edge at 3:1 or more against the edge at rest and
// the fill; a selected button's words read on its tint, and its frame stands
// out of it. In a window of Sioul's (a `theme`): every button with words that
// is not the main action is outlined in the edge, flat or not, never filled;
// the main action is filled with the accent; a selected one (checked) has the
// accent's frame, the tint, bold words and, one choice among several, a ✓,
// and is as wide selected as not; disabled, none is filled and its words are
// muted; a symbolic icon is tinted as the words, a colour one keeps its own
// colours; a lone arrow (◂ ▸) is outlined, an icon or a cross alone stays
// bare with a light ground under the pointer, as does a BareButton, which
// takes the selected look when chosen; a tool button follows the same rules
// at Basic's own size (StyleToolButton.qml); a text field, a text area one can
// type in, a number box and the boxes to tick have the field's fill and the
// edge, a read-only text area none; with the focus, a field's edge is 2 points
// of the focused edge; every size is Basic's; a field's menu (cut, copy,
// paste) comes at a right click, made then. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic as Basic
import QtQuick.Templates as T
import QtTest
import "../../qml"
import "../../qml/style"

Item {
    id: root

    width: 600
    height: 400

    // As main.qml makes it: its own `chosen` (the light or dark choice) beside the theme's colours.
    Theme {
        id: light

        readonly property string chosen: ""
    }
    Theme {
        id: dark

        dark: true
    }

    // A window of Sioul's stands in: its `theme` is what the overrides read.
    Window {
        id: sioulWindow

        readonly property var theme: light

        width: 700
        height: 900
        visible: true
        // As SioulWindow.qml gives the theme to Qt's controls.
        palette.base: light.field
        palette.windowText: light.text
        palette.buttonText: light.text
        palette.dark: light.accent
        palette.brightText: light.accentText

        Column {
            spacing: 8

            StyleButton {
                id: flat

                text: "Forget it"
                flat: true
                icon.name: "edit-delete"
            }
            StyleButton {
                id: iconAlone

                // Hover as on a computer (the offscreen platform says none).
                hoverEnabled: true
                text: "Delete"
                flat: true
                icon.name: "edit-delete"
                display: T.AbstractButton.IconOnly
            }
            StyleButton {
                id: arrowAlone

                text: "▸"
                flat: true
            }
            StyleButton {
                id: crossAlone

                text: "×"
            }
            BareButton {
                id: bare

                text: "▸  Server and folders"
            }
            Row {
                StyleButton {
                    id: flatChecked

                    text: "Week"
                    flat: true
                    checkable: true
                    autoExclusive: true
                    checked: true
                    // A page's own icon colour, which the selected tint would not read: the words' instead.
                    icon.name: "view-calendar"
                    icon.color: "#fbfaf7"
                }
                StyleButton {
                    id: otherChoice

                    text: "Month"
                    checkable: true
                    autoExclusive: true
                }
            }
            // Two toggles side by side, not one choice: no ✓.
            Row {
                StyleButton {
                    id: toggleOne

                    text: "Filters"
                    checkable: true
                    checked: true
                }
                StyleButton {
                    id: toggleTwo

                    text: "Select"
                    checkable: true
                    checked: true
                }
            }
            // A state that a page also calls `highlighted`: drawn selected, not as the main action.
            StyleButton {
                id: checkedAndHighlighted

                text: "Shown"
                checkable: true
                checked: true
                highlighted: true
            }
            StyleButton {
                id: toggle

                text: "Filters"
                checkable: true
                checked: true
            }
            StyleButton {
                id: filled

                text: "Save"
            }
            StyleButton {
                id: mainAction

                text: "Start"
                highlighted: true
            }
            StyleButton {
                id: mainDisabled

                text: "Send"
                highlighted: true
                enabled: false
            }
            StyleButton {
                id: colourIcon

                text: "Open the site"
                icon.name: "internet-web-browser"
            }
            // Apart: a checked tool button beside the toggle above would make it one choice among several.
            Row {
                StyleToolButton {
                    id: toolIcon

                    text: "Settings"
                    icon.name: "settings-configure"
                    display: T.AbstractButton.IconOnly
                }
                StyleToolButton {
                    id: toolWords

                    text: "Aa"
                }
                StyleToolButton {
                    id: toolChecked

                    text: "?"
                    checkable: true
                    checked: true
                }
                Basic.ToolButton {
                    id: basicTool

                    text: "Settings"
                    icon.name: "settings-configure"
                    display: T.AbstractButton.IconOnly
                }
            }
            BareButton {
                id: bareChosen

                text: "A topic"
                highlighted: true
            }
            StyleTextField {
                id: field

                placeholderText: "A name"
            }
            StyleTextArea {
                id: area

                text: "Some notes"
            }
            StyleTextArea {
                id: readOnlyArea

                text: "A link to copy"
                readOnly: true
            }
            StyleCheckBox {
                id: box

                text: "Done too"
            }
            StyleRadioButton {
                id: radio

                text: "Once"
            }
            StyleSpinBox {
                id: spin

                value: 3
            }
            // Basic's own, to measure against.
            Basic.Button {
                id: basicButton

                text: "Forget it"
                flat: true
                icon.name: "edit-delete"
            }
            // A Basic button with the arrow a bare button draws for its caret (Caret.qml): the same size.
            Basic.Button {
                id: basicBare

                text: "Server and folders"
                icon.name: "go-next"
                icon.width: bare.caretSide
                icon.height: bare.caretSide
                flat: true
            }
            Basic.TextField {
                id: basicField

                placeholderText: "A name"
            }
            Basic.TextArea {
                id: basicArea

                text: "Some notes"
            }
            Basic.CheckBox {
                id: basicBox

                text: "Done too"
            }
            Basic.RadioButton {
                id: basicRadio

                text: "Once"
            }
            Basic.SpinBox {
                id: basicSpin

                value: 3
            }
        }
    }

    // Rows in a column, outside any ListView, as what is coming shows them.
    Column {
        id: rowColumn

        y: 900

        Repeater {
            model: 3

            StyleItemDelegate {
                required property int index

                objectName: "columnRow" + index
                width: 200
                text: "Row " + index
            }
        }
    }

    TestCase {
        name: "Style"
        when: windowShown

        function lin(c) {
            return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)
        }
        function luminance(c) {
            return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
        }
        function contrast(a, b) {
            const la = luminance(a), lb = luminance(b)
            return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
        }

        function test_contrast_in_both_themes_data() {
            return [{ tag: "light", theme: light }, { tag: "dark", theme: dark }]
        }

        function test_contrast_in_both_themes(data) {
            const t = data.theme
            verify(contrast(t.text, t.field) >= 4.5, "text on a field: " + contrast(t.text, t.field).toFixed(2))
            verify(contrast(t.muted, t.field) >= 4.5, "a placeholder on a field: " + contrast(t.muted, t.field).toFixed(2))
            verify(!Qt.colorEqual(t.field, t.surface), "the field's fill is not the cards'")
            verify(contrast(t.field, t.surface) >= 1.1, "the field apart from the cards: " + contrast(t.field, t.surface).toFixed(2))
            for (const ground of ["field", "surface", "background", "button"])
                verify(contrast(t.edge, t[ground]) >= 3, "the edge against the " + ground + ": " + contrast(t.edge, t[ground]).toFixed(2))
            verify(contrast(t.focusEdge, t.edge) >= 3, "the focused edge against the edge at rest: " + contrast(t.focusEdge, t.edge).toFixed(2))
            verify(contrast(t.focusEdge, t.field) >= 3, "the focused edge against the fill: " + contrast(t.focusEdge, t.field).toFixed(2))
            // Selected: its words on its tint, its frame against the tint and the page; the main action's words on the accent.
            verify(contrast(t.text, t.chosenTint) >= 4.5, "text on a selected button: " + contrast(t.text, t.chosenTint).toFixed(2))
            verify(contrast(t.accent, t.chosenTint) >= 3, "the selected frame against its tint: " + contrast(t.accent, t.chosenTint).toFixed(2))
            verify(contrast(t.accent, t.background) >= 3, "the selected frame against the page: " + contrast(t.accent, t.background).toFixed(2))
            verify(contrast(t.accentText, t.accent) >= 4.5, "the main action's words: " + contrast(t.accentText, t.accent).toFixed(2))
            verify(!Qt.colorEqual(t.chosenTint, t.field), "a selected button is not a field")
        }

        function test_every_button_with_words_is_outlined() {
            for (const button of [flat, filled]) {
                verify(button.background.visible, button.text + ": drawn at rest")
                compare(button.background.color.a, 0, button.text + ": no fill, flat or not")
                compare(button.background.border.width, 1)
                verify(Qt.colorEqual(button.background.border.color, light.edge), button.text + ": in the theme's edge")
            }
            // Its icon tinted as its words: Qt 6.9 and 6.10's way, which 6.11 reads too.
            const label = flat.contentItem.children[0]
            verify(Qt.colorEqual(flat.icon.color, label.color), "the icon tinted as the words")
            verify(Qt.colorEqual(label.icon.color, label.color), "and drawn so")
            verify(Qt.colorEqual(flat.icon.color, basicButton.contentItem.color), "as Basic tints them")
            // Basic's size.
            compare(flat.implicitWidth, basicButton.implicitWidth)
            compare(flat.implicitHeight, basicButton.implicitHeight)
        }

        function test_the_main_action_is_filled_with_the_accent() {
            verify(Qt.colorEqual(mainAction.background.color, light.accent), "the accent")
            compare(mainAction.background.border.width, 0)
            verify(Qt.colorEqual(mainAction.contentItem.children[0].color, light.accentText), "its words")
            // Disabled, it is not filled: it shows it cannot be used now.
            compare(mainDisabled.background.color.a, 0, "no fill when disabled")
            verify(Qt.colorEqual(mainDisabled.contentItem.children[0].color, light.muted), "muted words")
        }

        function test_selected_is_not_the_main_action() {
            const background = flatChecked.background
            verify(Qt.colorEqual(background.color, light.chosenTint), "the tint")
            compare(background.border.width, 2)
            verify(Qt.colorEqual(background.border.color, light.accent), "the accent's frame")
            verify(!Qt.colorEqual(background.color, mainAction.background.color), "not the main action's fill")
            const label = flatChecked.contentItem.children[0]
            compare(label.font.weight, Font.DemiBold)
            compare(label.text, "✓  Week", "a ✓: one choice among two, said by `autoExclusive`")
            verify(Qt.colorEqual(label.color, light.text), "the window's words")
            verify(Qt.colorEqual(label.icon.color, light.text), "its icon in the words' colour, not the page's")
            // A toggle alone, or toggles side by side: selected, no ✓.
            compare(toggle.contentItem.children[0].text, "Filters")
            compare(toggleOne.contentItem.children[0].text, "Filters")
            compare(toggleTwo.contentItem.children[0].text, "Select")
            // Checked and highlighted: a state, drawn selected.
            verify(Qt.colorEqual(checkedAndHighlighted.background.color, light.chosenTint), "checked wins over highlighted")
            compare(checkedAndHighlighted.background.border.width, 2)
            // As wide chosen as not: the row does not move.
            const before = otherChoice.implicitWidth
            otherChoice.checked = true
            compare(otherChoice.contentItem.children[0].text, "✓  Month")
            compare(otherChoice.implicitWidth, before, "the same width")
            // autoExclusive unticked the other: both as they were.
            otherChoice.checked = false
            flatChecked.checked = true
        }

        // A tool button: Basic's grey square retired; an icon alone bare, words outlined, checked selected; Basic's size.
        function test_a_tool_button_follows_the_buttons() {
            filled.forceActiveFocus()
            verify(!toolIcon.background.visible, "an icon alone: bare at rest")
            verify(toolWords.background.visible && toolWords.background.color.a === 0, "words: no fill")
            compare(toolWords.background.border.width, 1, "words: outlined")
            verify(Qt.colorEqual(toolChecked.background.color, light.chosenTint), "checked: the selected tint")
            compare(toolChecked.background.border.width, 2)
            compare(toolIcon.implicitWidth, basicTool.implicitWidth)
            compare(toolIcon.implicitHeight, basicTool.implicitHeight)
        }

        function test_a_colour_icon_keeps_its_colours() {
            verify(light.ownColours("internet-web-browser"))
            verify(!light.ownColours("edit-delete"))
            const label = colourIcon.contentItem.children[0]
            compare(label.icon.color.a, 0, "not tinted: a colour icon would become a solid shape")
            verify(Qt.colorEqual(flat.contentItem.children[0].icon.color, flat.icon.color), "a symbolic one tinted")
        }

        function test_an_icon_an_arrow_and_a_bare_button_stay_bare() {
            verify(!iconAlone.background.visible, "an icon alone: no outline")
            verify(!crossAlone.background.visible, "a cross alone (×, a sign, not a letter): no outline")
            verify(arrowAlone.background.visible && arrowAlone.background.border.width === 1, "a lone arrow: outlined, a button, not a bullet")
            // Under the pointer, an icon alone shows a light ground.
            mouseMove(iconAlone, iconAlone.width / 2, iconAlone.height / 2)
            tryVerify(() => iconAlone.hovered, 1000, "hovered")
            verify(iconAlone.background.visible, "a ground under the pointer")
            verify(Qt.colorEqual(iconAlone.background.color, light.hover), "the theme's hover")
            mouseMove(filled, 2, 2)
            verify(!bare.background.visible, "a fold line: no outline")
            verify(Qt.colorEqual(bareChosen.background.color, light.chosenTint), "a bare button chosen: the selected look")
            compare(bareChosen.background.border.width, 2)
            compare(bare.implicitWidth, basicBare.implicitWidth, "a bare button's size is a button's")
            compare(bare.implicitHeight, basicBare.implicitHeight)
        }

        function test_fields_and_boxes_have_a_fill_and_an_edge() {
            // At rest: the focus elsewhere (the other tests give it to the fields).
            filled.forceActiveFocus()
            verify(Qt.colorEqual(field.background.color, light.field), "a text field: the field's fill")
            verify(Qt.colorEqual(field.background.border.color, light.edge), "and the edge")
            compare(field.background.border.width, 1)
            compare(field.implicitWidth, basicField.implicitWidth)
            compare(field.implicitHeight, basicField.implicitHeight)
            verify(area.background.visible, "a text area one types in: drawn")
            verify(Qt.colorEqual(area.background.color, light.field), "its fill")
            verify(Qt.colorEqual(area.background.border.color, light.edge), "its edge")
            compare(area.implicitWidth, basicArea.implicitWidth)
            compare(area.implicitHeight, basicArea.implicitHeight)
            verify(!readOnlyArea.background.visible, "a read-only one: bare words")
            for (const ticked of [box, radio]) {
                verify(Qt.colorEqual(ticked.indicator.color, light.field), ticked.text + ": the field's fill")
                verify(Qt.colorEqual(ticked.indicator.border.color, light.edge), ticked.text + ": the edge")
            }
            compare(box.implicitWidth, basicBox.implicitWidth)
            compare(box.implicitHeight, basicBox.implicitHeight)
            compare(radio.implicitWidth, basicRadio.implicitWidth)
            verify(Qt.colorEqual(spin.background.color, light.field), "a number box: the field's fill")
            verify(Qt.colorEqual(spin.background.border.color, light.edge), "and the edge")
            compare(spin.implicitWidth, basicSpin.implicitWidth)
            compare(spin.implicitHeight, basicSpin.implicitHeight)
        }

        function test_a_focused_field_shows_it() {
            sioulWindow.requestActivate()
            tryVerify(() => sioulWindow.active, 2000, "the window active")
            field.forceActiveFocus()
            tryVerify(() => field.activeFocus, 2000)
            compare(field.background.border.width, 2)
            verify(Qt.colorEqual(field.background.border.color, light.focusEdge), "the focused edge")
            area.forceActiveFocus()
            tryVerify(() => area.activeFocus, 2000)
            compare(area.background.border.width, 2)
            verify(Qt.colorEqual(area.background.border.color, light.focusEdge), "the text area's too")
        }

        // Cut, Copy, Paste and Select all (FieldMenu.qml), made at the first right click,
        // whatever the Qt version; Select all selects, nothing to cut or copy before.
        function test_a_field_s_menu_comes_at_a_right_click() {
            tryVerify(() => light.fieldMenu, 3000, "the fields' menu found")
            compare(area.T.ContextMenu.menu, null, "none made before it is asked")
            mouseClick(area, 20, 10, Qt.RightButton)
            tryVerify(() => area.T.ContextMenu.menu !== null, 1000, "made")
            const menu = area.T.ContextMenu.menu
            tryVerify(() => menu.visible, 1000, "open")
            compare(menu.count, 4, "Cut, Copy, Paste, Select all")
            const item = i => menu.itemAt(i)
            compare([item(0).text, item(1).text, item(2).text, item(3).text], [light.fieldWords.cut, light.fieldWords.copy, light.fieldWords.paste, light.fieldWords.selectAll])
            if (area.length > 0) {
                area.deselect()
                verify(!item(1).enabled, "nothing to copy without a selection")
                item(3).triggered()
                compare(area.selectedText.length, area.length, "Select all selects")
                verify(item(1).enabled, "then Copy")
            }
            menu.close()
        }

        function test_up_and_down_move_between_rows_outside_a_list() {
            const first = findChild(rowColumn, "columnRow0")
            const second = findChild(rowColumn, "columnRow1")
            rowColumn.Window.window.requestActivate()
            tryVerify(() => rowColumn.Window.window.active, 2000, "the test's window active")
            first.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => first.activeFocus, 2000, "the first row has the focus")
            keyClick(Qt.Key_Down)
            verify(second.activeFocus, "Down moves to the next row")
            keyClick(Qt.Key_Up)
            verify(first.activeFocus, "Up moves back")
            keyClick(Qt.Key_Up)
            verify(first.activeFocus, "Up on the first row keeps the focus where it is")
        }
    }
}
