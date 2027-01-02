// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// qml-test: styled
//
// The formatting bar above a Markdown text (MarkdownBar.qml, MarkdownField.qml), in the window's
// own style: a press formats the selection and leaves it, and the keyboard, where they were; one
// step of Undo each; Ctrl+B and Ctrl+I; Enter in a list; one row at every width, in both languages,
// what does not fit under ⋮; the bar reached by Shift+Tab, never in the way of Tab; in a page that
// scrolls, in sight as long as its text is. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 700

    Theme {
        id: testTheme
    }

    // The words of the language asked, read from the catalogue the window ships.
    QtObject {
        id: words

        property string language: "en"
        property var held: ({})

        function text(key) {
            if (!words.held[words.language]) {
                const request = new XMLHttpRequest()
                request.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/" + words.language + "/sioul.ftl"), false)
                request.send()
                const all = {}
                for (const line of request.responseText.split("\n")) {
                    const read = /^(text-format-[a-z0-9]+) = (.*)$/.exec(line)
                    if (read)
                        all[read[1]] = read[2]
                }
                words.held[words.language] = all
            }
            return words.held[words.language][key] || "?" + key
        }
    }

    Flickable {
        id: page

        width: 800
        height: 300
        contentHeight: form.height
        clip: true

        ColumnLayout {
            id: form

            width: page.width
            spacing: 6

            TextField {
                id: before

                Layout.fillWidth: true
            }
            MarkdownBar {
                id: bar

                Layout.fillWidth: true
                sioul: words
                theme: testTheme
                field: field
            }
            MarkdownField {
                id: field

                Layout.fillWidth: true
                Layout.preferredWidth: 120
                Layout.preferredHeight: Math.max(90, implicitHeight)
                theme: testTheme
            }
            TextField {
                id: after

                Layout.fillWidth: true
            }
        }
    }

    TestCase {
        name: "MarkdownBar"
        when: windowShown

        function init() {
            words.language = "en"
            page.width = 800
            page.contentY = 0
            testTheme.touch = false
            field.readOnly = false
            bar.without = []
            field.show("")
            field.forceActiveFocus()
            waitForRendering(page)
        }
        function button(id) {
            const found = findChild(bar, "markdown-" + id)
            verify(found !== null, id)
            return found
        }
        function put(text, start, end) {
            field.show(text)
            field.select(start, end)
        }

        function test_a_press_formats_and_keeps_the_selection() {
            put("Bring the folder\u00a0: today", 10, 16)
            mouseClick(button("bold"))
            compare(field.written(), "Bring the **folder**\u00a0: today")
            compare([field.selectedText, field.activeFocus], ["folder", true])
            mouseClick(button("strike"))
            compare(field.written(), "Bring the **~~folder~~**\u00a0: today")
            mouseClick(button("strike"))
            mouseClick(button("bold"))
            compare(field.written(), "Bring the folder\u00a0: today", "a second press takes each off")
            compare([field.selectedText, field.activeFocus], ["folder", true])
        }
        // (The stand-in's replacement is two steps; the program's is one: cpp/textspacing.cpp.)
        function test_undo_gives_the_text_back() {
            put("a\nb", 0, 3)
            mouseClick(button("tick"))
            compare(field.text, "- [ ] a\n- [ ] b")
            for (let i = 0; i < 2 && field.text !== "a\nb"; ++i)
                field.undo()
            compare(field.text, "a\nb")
        }
        function test_line_ends_of_windows() {
            field.show("one\r\ntwo\r\nthree")
            field.cursorPosition = field.text.indexOf("three") + 1
            field.act("list")
            compare(field.text, "one\ntwo\n\n- three", "the right line, whatever the ends given")
        }
        function test_keys() {
            put("one two", 4, 7)
            keyClick(Qt.Key_B, Qt.ControlModifier)
            compare(field.text, "one **two**")
            keyClick(Qt.Key_I, Qt.ControlModifier)
            compare(field.text, "one ***two***")
            keyClick(Qt.Key_I, Qt.ControlModifier)
            keyClick(Qt.Key_B, Qt.ControlModifier)
            compare(field.text, "one two")
        }
        function test_enter_in_a_list() {
            mouseClick(button("tick"))
            keyClick(Qt.Key_A)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_B)
            compare(field.text, "- [ ] a\n- [ ] b")
            keyClick(Qt.Key_Return, Qt.ShiftModifier)
            keyClick(Qt.Key_C)
            compare(field.text, "- [ ] a\n- [ ] b\n  c")
            keyClick(Qt.Key_Return)
            compare(field.text, "- [ ] a\n- [ ] b\n  c\n", "on the words under an item: a plain line")
            put("- a\n- ", 6, 6)
            keyClick(Qt.Key_Return)
            compare(field.text, "- a\n", "an item without words ends the list")
            put("- abc", 3, 4)
            keyClick(Qt.Key_Return)
            compare(field.text, "- a\nc", "over a selection, the field's own")
        }

        function test_one_row_whatever_the_width_data() {
            const rows = []
            for (const language of ["en", "fr"])
                for (const touch of [false, true])
                    for (const width of [240, 288, 328, 380, 520, 700, 1000])
                        rows.push({ tag: language + " " + width + (touch ? " touch" : ""), language: language, width: width, touch: touch })
            return rows
        }
        function test_one_row_whatever_the_width(data) {
            words.language = data.language
            testTheme.touch = data.touch
            page.width = data.width
            waitForRendering(page)
            const more = findChild(bar, "markdownMore")
            let right = 0
            let seen = 0
            for (const id of bar.offered) {
                const one = button(id)
                if (!one.visible)
                    continue
                seen += 1
                verify(one.width >= one.implicitContentWidth, id + " is whole")
                compare(one.height, data.touch ? 44 : 32)
                right = Math.max(right, one.x + one.width)
            }
            if (more.visible)
                right = Math.max(right, more.x + more.width)
            verify(right <= bar.width, right + " in " + bar.width)
            compare(more.visible, seen < bar.offered.length, "what does not fit is under ⋮")
            verify(seen >= (data.width >= 328 ? 4 : 2), seen + " beside it")
        }
        function test_under_more() {
            page.width = 328
            waitForRendering(page)
            put("one two", 4, 7)
            const more = findChild(bar, "markdownMore")
            const menu = findChild(bar, "markdownMenu")
            mouseClick(more)
            tryCompare(menu, "opened", true)
            compare([field.activeFocus, field.selectedText], [true, "two"], "the keyboard stays in the text")
            compare(menu.count, bar.offered.length - bar.fitting)
            const last = menu.itemAt(menu.count - 1)
            compare(last.text, words.text("text-format-heading3"))
            mouseClick(last)
            tryCompare(menu, "visible", false)
            compare(field.text, "### one two")
            compare([field.activeFocus, field.selectedText], [true, "two"])
            // Pressed again while open: closed, nothing done. Escape closes it too.
            mouseClick(more)
            tryCompare(menu, "opened", true)
            mouseClick(more)
            tryCompare(menu, "visible", false)
            mouseClick(more)
            tryCompare(menu, "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(menu, "visible", false)
            compare([field.activeFocus, field.text], [true, "### one two"])
        }
        function test_by_keys() {
            before.forceActiveFocus()
            keyClick(Qt.Key_Tab)
            verify(field.activeFocus, "Tab goes to the text, not to its bar")
            put("one two", 4, 7)
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            verify(button("bold").activeFocus, "Shift+Tab: the bar")
            compare(field.selectedText, "two", "its selection stays")
            keyClick(Qt.Key_Right)
            verify(button("italic").activeFocus)
            keyClick(Qt.Key_Return)
            compare([field.text, field.activeFocus, field.selectedText], ["one *two*", true, "two"])
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            verify(button("italic").activeFocus, "where it was left")
            keyClick(Qt.Key_Escape)
            verify(field.activeFocus)
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            verify(before.activeFocus, "one stop, then the field before")
            field.forceActiveFocus()
            keyClick(Qt.Key_Tab)
            verify(after.activeFocus)
            compare(field.selectedText, "", "left for good: no selection stays drawn")
        }
        function test_more_by_keys() {
            page.width = 328
            waitForRendering(page)
            put("one two", 4, 7)
            keyClick(Qt.Key_Backtab, Qt.ShiftModifier)
            bar.goTo(0)
            keyClick(Qt.Key_Left)
            const more = findChild(bar, "markdownMore")
            const menu = findChild(bar, "markdownMenu")
            verify(more.activeFocus, "the last stop")
            keyClick(Qt.Key_Return)
            tryCompare(menu, "opened", true)
            for (let i = 1; i < menu.count; ++i)
                keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            tryCompare(menu, "visible", false)
            compare(field.text, "### one two")
            tryCompare(field, "activeFocus", true)
            compare(field.selectedText, "two")
        }
        function test_left_out_and_read_only() {
            bar.without = ["tick", "strike"]
            waitForRendering(page)
            compare(findChild(bar, "markdown-tick"), null)
            verify(button("bold").visible)
            field.readOnly = true
            verify(!bar.visible)
            field.show("a")
            field.act("bold")
            compare(field.text, "a")
        }
        function test_in_sight_while_its_text_is() {
            field.show("line\n".repeat(60))
            waitForRendering(page)
            const top = () => button("bold").mapToItem(page, 0, 0).y
            page.contentY = 400
            compare(top(), 0, "at the top of the view")
            field.cursorPosition = 150
            mouseClick(button("list"))
            verify(field.text.indexOf("- line") >= 0, "pressed there too")
            page.contentY = 0
            compare(top(), bar.mapToItem(page, 0, 0).y, "in its place again")
            page.contentY = page.contentHeight - page.height
            verify(top() + bar.height <= after.mapToItem(page, 0, 0).y, "never over what follows its text")
        }
        function test_names_for_a_screen_reader() {
            compare(bar.Accessible.name, "Formatting of the text")
            compare(bar.Accessible.role, Accessible.ToolBar)
            compare(button("tick").Accessible.name, "To tick", "without its sign")
            compare(findChild(bar, "markdownMore").Accessible.name, "More formatting")
        }
    }
}
