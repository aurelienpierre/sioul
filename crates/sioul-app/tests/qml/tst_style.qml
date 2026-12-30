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
            // The Agenda's mark of « Liste »'s filters (AgendaPage.qml's ListFilterMark), tinted.
            StyleButton {
                id: listTag

                text: "Restricted by the filters of « List »"
                flat: true
                icon.name: "sioul-tag"
                icon.color: light.accent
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
            PlainComboBox {
                id: combo

                model: ["Waits", "Frees"]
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
            // Actions round, filters square (the owner's rule of 22 December 2026): the shape is
            // Theme.qml's `corners`, by a declared `chooses`, never set by hand; the role stays a button's.
            Row {
                StyleButton {
                    id: agendasLike

                    // AgendaFilter.qml: a list of agendas to tick opens under it.
                    text: "Agendas"
                    icon.name: "view-calendar"
                    property bool chooses: true
                }
                StyleButton {
                    id: newLike

                    text: "New event"
                    icon.name: "appointment-new"
                }
                StyleToolButton {
                    id: toolFilter

                    text: "Filters"
                    property bool chooses: true
                }
                StyleButton {
                    id: columnHead

                    text: "Name"
                    flat: true
                    property bool chooses: true
                }
                BareButton {
                    id: bareOption

                    text: "By date"
                    highlighted: true
                    property bool chooses: true
                }
                DropDown {
                    id: dropLike

                    theme: light
                    text: "Category"
                }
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

    // Rows in three groups: 0 to 2, 3 to 5, 6 and 7.
    Flickable {
        id: groupedColumn

        x: 1100
        width: 200
        height: 400
        contentHeight: 320

        Column {
            Repeater {
                model: 8

                StyleItemDelegate {
                    required property int index

                    objectName: "grouped" + index
                    startsGroup: index % 3 === 0
                    width: 200
                    height: 40
                    text: "Row " + index
                }
            }
        }
    }

    // A Porch's column in a scrolled page: a section's header and its "?", then
    // rows each holding two buttons of their own; one row hidden, one disabled.
    // Every row and the header 40 points high, so that a page of the view (200
    // points) holds four rows below the one with the focus.
    Flickable {
        id: porchLike

        x: 700
        width: 300
        height: 200
        contentHeight: porchColumn.height
        clip: true

        Column {
            id: porchColumn

            width: 300

            Row {
                StyleItemDelegate {
                    objectName: "porchHeader"
                    width: 260
                    height: 40
                    text: "From people you know"
                }
                Basic.Button {
                    objectName: "porchHelp"
                    width: 40
                    height: 40
                    text: "?"
                }
            }
            Repeater {
                model: 8

                StyleItemDelegate {
                    id: porchRow

                    required property int index

                    objectName: "porchRow" + porchRow.index
                    visible: porchRow.index !== 3
                    enabled: porchRow.index !== 5
                    width: 300
                    height: 40
                    text: "Message " + porchRow.index

                    contentItem: Row {
                        spacing: 4

                        Basic.Label {
                            width: 100
                            text: porchRow.text
                        }
                        Basic.Button {
                            objectName: "porchOpen" + porchRow.index
                            text: "Open"
                        }
                        Basic.Button {
                            text: "Dismiss"
                        }
                    }
                }
            }
        }
    }

    // A mailbox's list: rows 2 and 3 folded in a conversation (hidden, no room
    // taken), row 6 disabled.
    ListView {
        id: foldedList

        x: 700
        y: 300
        width: 300
        height: 200
        model: 8

        delegate: StyleItemDelegate {
            id: foldedRow

            required property int index

            objectName: "foldedRow" + foldedRow.index
            visible: foldedRow.index !== 2 && foldedRow.index !== 3
            enabled: foldedRow.index !== 6
            width: 280
            height: visible ? 40 : 0
            text: "Message " + foldedRow.index
        }
    }

    // What is coming: a list of days, each its title and its rows laid by a Repeater.
    ListView {
        id: daysLike

        x: 700
        y: 600
        width: 300
        height: 300
        spacing: 12
        model: 4

        delegate: Column {
            id: dayLike

            required property int index

            width: 280

            Basic.Label {
                text: "Day " + dayLike.index
            }
            Repeater {
                model: 3

                StyleItemDelegate {
                    required property int index

                    objectName: "dayRow" + dayLike.index + "." + index
                    width: 280
                    text: "Appointment " + index
                }
            }
        }
    }

    TestCase {
        name: "Style"
        when: windowShown

        // The test's window active, the focus on `item` as Tab gives it.
        function focusOn(item) {
            item.Window.window.requestActivate()
            tryVerify(() => item.Window.window.active, 2000, "the test's window active")
            item.forceActiveFocus(Qt.TabFocusReason)
            tryVerify(() => item.activeFocus, 2000, "the focus on " + item.objectName)
        }

        // After each key, the item with the focus by its name.
        function focusedAfter(key) {
            keyClick(key)
            const item = porchLike.Window.activeFocusItem
            return item ? item.objectName : "(nothing)"
        }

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
            // Slimmer than Basic's (30 December 2026): 32 points, as a field, its icon 16 beside its
            // words, as wide as they are; its words whole.
            compare(flat.implicitHeight, 32)
            compare(flat.implicitHeight, field.implicitHeight, "a button and a field: one height")
            compare(flat.icon.width, 16)
            verify(flat.implicitWidth < basicButton.implicitWidth)
            verify(flat.implicitWidth >= flat.implicitContentWidth + flat.leftPadding + flat.rightPadding, "no word cut")
            compare(iconAlone.implicitWidth, iconAlone.implicitHeight, "an icon alone: a square")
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

        // 16r: « Agendas » was drawn rounded though it is a filter. A filter (a drop-down, a
        // button that opens a list of choices, a choice in such a list, a sortable column's
        // head) is square; an action (New, ⚙, a tool button's words, a fold line) is rounded.
        function test_actions_are_round_and_filters_square() {
            verify(light.radius > 0)
            compare(newLike.background.radius, light.radius, "an action: rounded")
            compare(toolWords.background.radius, light.radius, "a tool button's action: rounded")
            compare(bare.background.radius, light.radius, "a fold line: rounded under the pointer")
            compare(agendasLike.background.radius, 0, "« Agendas », a filter: square")
            compare(toolFilter.background.radius, 0, "a tool button that opens filters: square")
            compare(columnHead.background.radius, 0, "a sortable column's head: square")
            compare(bareOption.background.radius, 0, "a choice of a filter's list: square")
            compare(dropLike.background.radius, 0, "a drop-down: square")
            compare(dropLike.Accessible.role, Accessible.ComboBox)
            // One place decides: the theme, by the declared `chooses`, never by the role.
            verify(light.chooses(agendasLike) && light.chooses(dropLike))
            verify(!light.chooses(newLike) && !light.chooses(null))
            // R5-1: a filter keeps the role of a button, so that screen readers keep its
            // press action (Qt offers « press » to a PushButton, not to a ButtonDropDown,
            // a ListItem or a ColumnHeader).
            // Offscreen, no screen reader asks: an unset role reads 0 (none), which a
            // Controls button answers as a push button once one asks.
            for (const button of [agendasLike, toolFilter, columnHead, bareOption])
                verify(button.Accessible.role === Accessible.NoRole || button.Accessible.role === Accessible.Button, button.text + ": heard as a button")
        }

        function test_a_colour_icon_keeps_its_colours() {
            verify(light.ownColours("internet-web-browser"))
            verify(!light.ownColours("edit-delete"))
            const label = colourIcon.contentItem.children[0]
            compare(label.icon.color.a, 0, "not tinted: a colour icon would become a solid shape")
            verify(Qt.colorEqual(flat.contentItem.children[0].icon.color, flat.icon.color), "a symbolic one tinted")
        }

        // Review-3 T2: the Agenda's tag was Breeze's "tag", drawn in its own colours (a colour
        // icon at 32 points), so the accent never reached it. Its own symbolic one is drawn tinted.
        function test_the_list_s_tag_is_drawn_in_the_colour_asked() {
            verify(light.ownColours("tag"), "Breeze's tag keeps its colours")
            verify(!light.ownColours("sioul-tag"))
            verify(Qt.colorEqual(listTag.contentItem.children[0].icon.color, light.accent), "drawn in the accent")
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
            // Slimmer than Basic's (16 December 2026): 32 points drawn, under a button's 40, its
            // words whole; on a touch screen 44 to the finger, the drawing still 32.
            compare(field.implicitHeight, 32)
            verify(field.implicitHeight < basicField.implicitHeight && field.implicitHeight <= basicButton.implicitHeight)
            verify(field.contentHeight + field.topPadding + field.bottomPadding <= field.implicitHeight, "no word clipped")
            verify(area.background.visible, "a text area one types in: drawn")
            verify(Qt.colorEqual(area.background.color, light.field), "its fill")
            verify(Qt.colorEqual(area.background.border.color, light.edge), "its edge")
            compare(area.implicitWidth, basicArea.implicitWidth)
            verify(area.implicitHeight <= basicArea.implicitHeight, "a text area no taller than Basic's")
            compare(area.topPadding, 4)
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
            compare(spin.implicitHeight, field.implicitHeight, "a number box: a field's height")
            compare(combo.implicitHeight, field.implicitHeight, "a combo box too")
        }

        // On a touch screen, 44 points to the finger and the drawing still 32, for a button as for
        // a field, a number box and a combo box: side by side, their frames line up.
        function test_a_finger_has_its_room_around_the_drawing() {
            light.touch = true
            for (const control of [flat, field, spin, combo]) {
                compare(control.implicitHeight, 44, control + ": a finger's room")
                compare(control.topInset, 6)
                compare(control.bottomInset, 6)
            }
            light.touch = false
            for (const control of [flat, field, spin, combo])
                compare(control.implicitHeight, 32, control + ": a pointer's")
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

        // The recheck of 11 December 2026: on the Porch, Down stopped on a row's
        // first button and the focus went nowhere. Up and Down go from row to row
        // past the rows' own buttons, a hidden or disabled row skipped, the
        // header included; at either end the focus stays.
        function test_up_and_down_go_past_a_row_s_own_buttons() {
            porchLike.contentY = 0
            focusOn(findChild(porchLike, "porchRow0"))
            compare(focusedAfter(Qt.Key_Down), "porchRow1", "the next row, not its button")
            compare(focusedAfter(Qt.Key_Down), "porchRow2")
            compare(focusedAfter(Qt.Key_Down), "porchRow4", "a hidden row skipped")
            compare(focusedAfter(Qt.Key_Down), "porchRow6", "a disabled row skipped")
            compare(focusedAfter(Qt.Key_Down), "porchRow7")
            compare(focusedAfter(Qt.Key_Down), "porchRow7", "the last row keeps the focus")
            compare(focusedAfter(Qt.Key_Up), "porchRow6")
            focusOn(findChild(porchLike, "porchRow0"))
            compare(focusedAfter(Qt.Key_Up), "porchHeader", "the section's header above its first row")
            compare(focusedAfter(Qt.Key_Up), "porchHeader", "the first keeps the focus")
            compare(focusedAfter(Qt.Key_Down), "porchRow0", "past the header's ?")
        }

        // Ctrl+Down and Ctrl+Up: the first row of the group after and before.
        function test_ctrl_goes_from_group_to_group() {
            const first = i => findChild(groupedColumn, "grouped" + i)
            focusOn(first(1))
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            verify(first(3).activeFocus, "the next group")
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            verify(first(6).activeFocus)
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            verify(first(7).activeFocus, "no group after: a screen on, to the last")
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            verify(first(6).activeFocus, "from inside a group, its own first row")
            keyClick(Qt.Key_Up, Qt.ControlModifier)
            verify(first(3).activeFocus)
            // Rows of no group leave the key alone.
            focusOn(findChild(rowColumn, "columnRow0"))
            keyClick(Qt.Key_Down, Qt.ControlModifier)
            verify(findChild(rowColumn, "columnRow0").activeFocus)
        }

        // A key a button inside a row leaves is not the row's: the focus stays on it.
        function test_a_key_inside_a_row_stays_there() {
            const open = findChild(porchLike, "porchOpen1")
            focusOn(open)
            compare(focusedAfter(Qt.Key_Down), "porchOpen1")
            compare(focusedAfter(Qt.Key_Up), "porchOpen1")
        }

        // Tab leaves a text of several lines, forward and back, and types nothing in it.
        function test_tab_leaves_a_text_area() {
            const typed = area.text
            focusOn(area)
            verify(area.activeFocus)
            keyClick(Qt.Key_Tab)
            verify(!area.activeFocus, "on to the next")
            compare(area.text, typed)
            area.forceActiveFocus()
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            verify(!area.activeFocus, "back to the one before")
            verify(field.activeFocus)
            compare(area.text, typed)
        }

        // Home and End: the first and the last row; Page Down and Page Up: the
        // farthest row within a page of the view (200 points less the row's 40).
        function test_home_end_and_the_pages() {
            focusOn(findChild(porchLike, "porchRow4"))
            compare(focusedAfter(Qt.Key_Home), "porchHeader")
            compare(focusedAfter(Qt.Key_End), "porchRow7")
            compare(focusedAfter(Qt.Key_Home), "porchHeader")
            compare(focusedAfter(Qt.Key_PageDown), "porchRow4", "160 points down at most")
            compare(focusedAfter(Qt.Key_PageDown), "porchRow7")
            compare(focusedAfter(Qt.Key_PageUp), "porchRow2", "160 points up at most")
            // With a modifier, a key is not the row's.
            keyClick(Qt.Key_Down, Qt.ShiftModifier)
            compare(porchLike.Window.activeFocusItem.objectName, "porchRow2")
        }

        // A list whose rows fold (a mailbox's conversations): Down skips the hidden
        // ones and a disabled one; Home, End; the list's current row follows.
        function test_a_list_s_hidden_rows_are_skipped() {
            foldedList.positionViewAtBeginning()
            focusOn(foldedList.itemAtIndex(0))
            compare(focusedAfter(Qt.Key_Down), "foldedRow1")
            compare(focusedAfter(Qt.Key_Down), "foldedRow4", "two rows folded, skipped")
            compare(foldedList.currentIndex, 4, "the list's current row follows")
            compare(focusedAfter(Qt.Key_Down), "foldedRow5")
            compare(focusedAfter(Qt.Key_Down), "foldedRow7", "a disabled row skipped")
            compare(focusedAfter(Qt.Key_Down), "foldedRow7", "the last keeps the focus")
            compare(focusedAfter(Qt.Key_Up), "foldedRow5")
            compare(focusedAfter(Qt.Key_Home), "foldedRow0")
            compare(focusedAfter(Qt.Key_Up), "foldedRow0", "the first keeps the focus")
            compare(focusedAfter(Qt.Key_End), "foldedRow7")
            compare(foldedList.currentIndex, 7)
        }

        // Rows laid inside a list's own rows (the Agenda's days): Up and Down
        // cross from one day to the next and back, and the list never takes the
        // key (the recheck of 11 December 2026: on the Agenda, Up did nothing and
        // Down lost the focus).
        function test_rows_inside_a_list_s_days() {
            daysLike.positionViewAtBeginning()
            focusOn(findChild(daysLike, "dayRow0.0"))
            compare(focusedAfter(Qt.Key_Down), "dayRow0.1")
            compare(focusedAfter(Qt.Key_Down), "dayRow0.2")
            compare(focusedAfter(Qt.Key_Down), "dayRow1.0", "the next day's first")
            compare(focusedAfter(Qt.Key_Up), "dayRow0.2", "back to the day before")
            compare(focusedAfter(Qt.Key_Up), "dayRow0.1")
            compare(focusedAfter(Qt.Key_Up), "dayRow0.0")
            compare(focusedAfter(Qt.Key_Up), "dayRow0.0", "the first keeps the focus")
            compare(daysLike.currentIndex, 0, "the list's own row did not move")
        }
    }
}
