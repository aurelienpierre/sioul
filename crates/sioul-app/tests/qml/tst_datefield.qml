// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The date picker (DateField.qml): its month arrows have a name a screen
// reader says and a tip shows, "Previous month: September 2026", in
// Sioul's words; the month alone where no words are given. It behaves as the
// hour's panel does (ClockField.qml): the button or Alt+Down opens it, a click
// outside keeps, Esc gives back, Tab goes past the button; a day picked moves on
// to the hour beside it. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 500

    Theme {
        id: testTheme
    }

    Theme {
        id: touchTheme

        touch: true
    }

    QtObject {
        id: mock

        readonly property var words: ({
            "date-month-previous": "Previous month: {month}",
            "date-month-next": "Next month: {month}"
        })

        function text(key) {
            return mock.words[key] || key
        }
        function textWith(key, name, value) {
            return mock.text(key).replace("{" + name + "}", value)
        }
    }

    DateField {
        id: named

        theme: testTheme
        sioul: mock
        locale: Qt.locale("en_GB")
        shownYear: 2026
        shownMonth: 9
    }

    DateField {
        id: bare

        theme: testTheme
        locale: Qt.locale("en_GB")
        shownYear: 2026
        shownMonth: 0
    }

    Component {
        id: dateComponent

        DateField {
            x: 20
            y: 20
            theme: testTheme
            sioul: mock
            locale: Qt.locale("en_GB")
            date: "2026-11-05"
        }
    }

    Component {
        id: hourComponent

        ClockField {
            x: 240
            y: 20
            theme: testTheme
        }
    }

    Component {
        id: nextComponent

        TextField {
            x: 400
            y: 20
            width: 100
        }
    }

    TestCase {
        name: "DateField"
        when: windowShown

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found)
                    return found
            }
            return null
        }

        // A day's cell of the month, by its number in the month shown.
        function dayCell(month, day) {
            const kids = month.contentItem.children
            for (let i = 0; i < kids.length; ++i)
                if (kids[i].model && kids[i].model.day === day && kids[i].model.month === month.month)
                    return kids[i]
            return null
        }

        function pickDay(date, day) {
            const month = find(date.monthPopup.contentItem, "dateMonth")
            tryVerify(() => dayCell(month, day) !== null)
            mouseClick(dayCell(month, day))
        }

        // A date given from outside (a filter's « Entre deux dates » set back, a form opened on
        // another task) while the field is empty, being typed, or whole: its mask follows
        // without a binding loop ("Binding loop detected for property inputMask" in the Tasks
        // head's « Plus de critères… », 22 December 2026).
        function test_a_date_given_from_outside_makes_no_binding_loop() {
            failOnWarning(/Binding loop/)
            const date = createTemporaryObject(dateComponent, root, { date: "" })
            const text = find(date, "dateText")
            compare(text.inputMask, "", "empty at rest: no mask")
            for (const given of ["2026-12-1_", "2026-12-18", "", "2026-01-05", "____-__-__", ""]) {
                date.date = given
                compare(text.inputMask.replace(/;.*$/, ""), /[0-9]/.test(given) ? "9999-99-99" : "", "the mask for " + JSON.stringify(given))
            }
            text.forceActiveFocus()
            compare(text.inputMask.replace(/;.*$/, ""), "9999-99-99", "being typed: the mask")
            date.date = "2026-03-04"
            compare(text.text, "2026-03-04")
        }

        // A date not given yet, as a task's "can start" or "date asked" (reported on a real
        // session, 19 November 2026): at rest the field shows its example, not the mask's
        // bare dashes; a click types from the first place; emptied, it is empty again; and
        // the month opens on today's, never on January 1900.
        function test_an_empty_date_shows_its_example_and_opens_on_today() {
            const date = createTemporaryObject(dateComponent, root, { date: "" })
            const text = find(date, "dateText")
            compare(text.text, "", "no dashes at rest")
            compare(text.length, 0, "so its example shows")
            // A click far to the right of the field's first place.
            mouseClick(text, text.width - 10, text.height / 2)
            tryCompare(text, "activeFocus", true)
            compare(text.cursorPosition, 0, "typed from the first place")
            for (const digit of "20261205")
                keyClick(digit)
            compare(date.date, "2026-12-05")
            // Emptied: no date, not two dashes; and typed again from the first place.
            text.selectAll()
            keyClick(Qt.Key_Delete)
            compare(date.date, "", "dashes alone are no date")
            for (const digit of "2027")
                keyClick(digit)
            verify(date.date.startsWith("2027"), date.date)
            // A date not whole yet: the month opens on today's, as for an empty one.
            date.openMonth()
            const today = new Date()
            verify(Math.abs(date.shownYear - today.getFullYear()) <= 1, "the year shown: " + date.shownYear)
            date.monthPopup.close()
            // At rest again and empty, the example is back.
            text.selectAll()
            keyClick(Qt.Key_Delete)
            root.forceActiveFocus()
            tryCompare(text, "activeFocus", false)
            compare(text.text, "")
        }

        // A day without its year (a contact's birthday, card-unity step 13b): shown and typed as
        // « --05-12 », its mask holds no year; the month opens on its month of this year; a day
        // picked gives its day and month alone; a whole date again once `yearless` is let go.
        function test_a_day_without_its_year() {
            const date = createTemporaryObject(dateComponent, root, { date: "--05-12", yearless: true })
            const text = find(date, "dateText")
            compare(text.inputMask.replace(/;.*$/, ""), "--99-99", "no year in the mask")
            compare(text.text, "--05-12")
            mouseClick(find(date, "dateButton"))
            verify(date.monthOpen)
            compare(date.shownYear, new Date().getFullYear(), "this year's month")
            compare(date.shownMonth, 4)
            pickDay(date, 20)
            compare(date.date, "--05-20", "the day picked without its year")
            verify(!date.monthOpen)
            text.forceActiveFocus()
            text.selectAll()
            keyClick(Qt.Key_Delete)
            compare(date.date, "", "emptied")
            compare(text.cursorPosition, 2, "typed after the two dashes")
            for (const digit of "0229")
                keyClick(digit)
            compare(date.date, "--02-29", "typed: its month, then its day")
            date.yearless = false
            date.date = "2026-03-04"
            compare(text.inputMask.replace(/;.*$/, ""), "9999-99-99", "a whole date's mask again")
            compare(text.text, "2026-03-04")
        }

        // What a phone's keyboard does to the text: `taken` characters before the cursor taken back,
        // then `words` written in their place (Qt's input method events come to this).
        function compose(text, taken, words) {
            const at = text.cursorPosition - taken
            text.remove(at, text.cursorPosition)
            text.insert(at, words)
            text.textEdited()
        }

        function touchDate(given) {
            const date = createTemporaryObject(dateComponent, root, Object.assign({ theme: touchTheme }, given))
            const text = find(date, "dateText")
            compare(text.inputMask, "", "no mask under a phone's keyboard")
            verify((text.inputMethodHints & Qt.ImhDate) !== 0, "the keys of a date")
            mouseClick(text, 20, text.height / 2)
            tryCompare(text, "activeFocus", true)
            tryCompare(text, "selectedText", given.date, 2000, "what it holds is typed over")
            return { date: date, text: text }
        }

        // On a touch screen, the digits are read whatever the way they come: one at a time, the word
        // taken back and written again at each digit, whole at once, with what separates them or not.
        function test_a_phone_s_keyboard_data() {
            return [
                { tag: "digits", typed: "20281031", again: false },
                { tag: "the word written again at each digit", typed: "20281031", again: true },
                { tag: "dashes", typed: "2028-10-31", again: false },
                { tag: "dashes, written again", typed: "2028-10-31", again: true },
                { tag: "slashes", typed: "2028/10/31", again: false },
                { tag: "a month of one digit", typed: "2028-9-30", again: true, date: "2028-09-30" }
            ]
        }
        function test_a_phone_s_keyboard(data) {
            const want = data.date || "2028-10-31"
            for (const held of ["", "2026-11-05"]) {
                const { date, text } = touchDate({ date: held })
                if (held !== "")
                    keyClick(Qt.Key_Backspace)
                for (let i = 0; i < data.typed.length; ++i) {
                    compose(text, data.again ? i : 0, data.again ? data.typed.slice(0, i + 1) : data.typed[i])
                    compare(text.text, data.typed.slice(0, i + 1), "never rewritten while one types")
                }
                // A month on one digit may have another to come until the field is left.
                compare(date.settled(), data.date === undefined)
                root.forceActiveFocus()
                compare(date.date, want)
                verify(date.settled())
                tryCompare(text, "text", want)
                // Whole at once.
                text.forceActiveFocus()
                text.clear()
                compose(text, 0, data.typed)
                root.forceActiveFocus()
                compare(date.date, want)
                date.destroy()
            }
        }

        // A date not whole is none, and one given meanwhile shows in the place of what was typed.
        function test_a_phone_s_date_not_whole() {
            const { date, text } = touchDate({ date: "2026-11-05" })
            date.given = ["2026-11-05"]
            for (const digit of "2028103")
                keyClick(digit)
            compare(date.date, "2028-10-3")
            verify(!date.settled(), "not whole")
            date.date = "2027-01-02"
            compare(text.text, "2027-01-02", "given from outside")
            text.selectAll()
            for (const digit of "202810311")
                keyClick(digit)
            verify(!date.settled(), "a digit too many")
            compare(date.date, "202810311", "no day at its start")
            root.forceActiveFocus()
            tryCompare(text, "text", "2026-11-05", 2000, "what its form holds")
        }

        // A phone's keyboard takes the date selected out before it writes the first digit over it: its
        // form is told nothing until a day is there, and nothing at all when it is left half typed.
        function test_a_date_typed_over_is_never_told_empty() {
            const { date, text } = touchDate({ date: "2026-11-30" })
            date.given = ["2026-11-30"]
            const told = []
            date.edited.connect(() => {
                if (date.settled())
                    told.push(date.date)
            })
            const over = digits => {
                // Each of the two is an edit told by Qt itself.
                text.remove(text.selectionStart, text.selectionEnd)
                for (const digit of digits)
                    text.insert(text.cursorPosition, digit)
            }
            over("202")
            root.forceActiveFocus()
            tryCompare(text, "text", "2026-11-30", 2000, "left half typed: the date held")
            compare(told, [], "nothing told")
            text.forceActiveFocus()
            tryCompare(text, "selectedText", "2026-11-30")
            over("20270115")
            compare(told, ["2027-01-15"], "the day alone")
            root.forceActiveFocus()
            compare(told, ["2027-01-15"], "once")
            // Emptied, and left so: told then.
            date.given = ["2027-01-15"]
            text.forceActiveFocus()
            tryCompare(text, "selectedText", "2027-01-15")
            over("")
            compare(told.length, 1, "not yet")
            root.forceActiveFocus()
            compare(told, ["2027-01-15", ""], "the date taken out")
        }

        // What is read as the field is left: a month and a day on one digit each; eight digits day
        // first. A month corrected in place is no other month on its way.
        function test_a_phone_s_date_as_it_is_left_data() {
            return [
                { tag: "one digit each", typed: "2027-1-5", typing: "", left: "2027-01-05" },
                { tag: "a day with a digit to come", typed: "2027-01-5", typing: "", left: "2026-11-05" },
                { tag: "day first", typed: "31102026", typing: "2026-10-31", left: "2026-10-31" },
                { tag: "day first, slashes", typed: "31/12/2026", typing: "2026-12-31", left: "2026-12-31" },
                { tag: "a day that is none, never one of the year 229", typed: "2011-02-29", typing: "", left: "2026-11-05" },
                { tag: "ten digits", typed: "2026101512", typing: "", left: "2026-11-05" }
            ]
        }
        function test_a_phone_s_date_as_it_is_left(data) {
            const { date, text } = touchDate({ date: "2026-11-05" })
            date.given = ["2026-11-05"]
            keyClick(Qt.Key_Backspace)
            compose(text, 0, data.typed)
            compare(date.settled() ? date.date : "", data.typing)
            root.forceActiveFocus()
            compare(date.date, data.left)
            tryCompare(text, "text", data.left)
        }
        function test_a_digit_corrected_in_place_is_no_other_day() {
            const { date, text } = touchDate({ date: "2011-04-03" })
            const told = []
            date.edited.connect(() => {
                if (date.settled())
                    told.push(date.date)
            })
            text.deselect()
            text.cursorPosition = 9
            compose(text, 1, "")
            compose(text, 0, "1")
            compare(date.date, "2011-04-13")
            verify(told.every(day => day === "2011-04-13"), told.join(" "))
        }
        function test_a_month_corrected_in_place() {
            const { date, text } = touchDate({ date: "2026-10-05" })
            text.deselect()
            text.cursorPosition = 7
            compose(text, 1, "")
            verify(!date.settled(), "2026-1-05 is not January yet")
            compose(text, 0, "2")
            compare(date.date, "2026-12-05")
        }

        // The same for a day without its year, and for a date emptied.
        function test_a_phone_s_day_without_its_year() {
            const { date, text } = touchDate({ date: "--05-12", yearless: true })
            for (const digit of "0229")
                keyClick(digit)
            compare(date.date, "--02-29")
            text.selectAll()
            keyClick(Qt.Key_Backspace)
            compare(date.date, "", "emptied")
            for (const key of "--12-25")
                keyClick(key)
            compare(date.date, "--12-25")
            root.forceActiveFocus()
            tryCompare(text, "text", "--12-25")
        }

        function test_the_arrows_are_named() {
            compare(named.arrowName(-1), "Previous month: September 2026")
            compare(named.arrowName(1), "Next month: November 2026")
        }

        function test_across_a_year() {
            compare(bare.arrowName(-1), "December 2025", "the month alone, without words")
            compare(bare.arrowName(1), "February 2026")
        }

        // The button opens the month on the date's own, a day applies and closes it.
        function test_a_day_applies_and_closes() {
            const date = createTemporaryObject(dateComponent, root)
            let edited = 0
            date.edited.connect(() => edited++)
            mouseClick(find(date, "dateButton"))
            verify(date.monthOpen)
            compare(date.shownYear, 2026)
            compare(date.shownMonth, 10)
            pickDay(date, 10)
            compare(date.date, "2026-11-10")
            compare(edited, 1)
            verify(!date.monthOpen)
        }

        function test_the_button_closes_what_it_opened() {
            const date = createTemporaryObject(dateComponent, root)
            mouseClick(find(date, "dateButton"))
            mouseClick(find(date, "dateButton"))
            verify(!date.monthOpen, "closed, not reopened")
        }

        function test_a_click_outside_keeps() {
            const date = createTemporaryObject(dateComponent, root)
            mouseClick(find(date, "dateButton"))
            mouseClick(root, root.width - 10, root.height - 10)
            verify(!date.monthOpen)
            compare(date.date, "2026-11-05")
        }

        // Alt+Down opens it with the focus left in the field; Esc gives back a date
        // typed beside it and closes the month alone.
        function test_alt_down_and_esc() {
            const date = createTemporaryObject(dateComponent, root)
            const field = find(date, "dateText")
            field.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Down, Qt.AltModifier)
            verify(date.monthOpen, "Alt+Down opens it")
            verify(field.activeFocus, "the focus stays in the field")
            for (const key of "20261225")
                keyClick(key)
            compare(date.date, "2026-12-25", "typed beside it")
            keyClick(Qt.Key_Escape)
            verify(!date.monthOpen)
            compare(date.date, "2026-11-05", "the earlier one")
        }

        // The arrows turn the months with the focus left in the field: Esc still works there,
        // and Tab away closes the month; hidden too.
        function test_the_arrows_tab_away_and_hidden() {
            const date = createTemporaryObject(dateComponent, root)
            const field = find(date, "dateText")
            const after = createTemporaryObject(nextComponent, root)
            field.KeyNavigation.tab = after
            mouseClick(find(date, "dateButton"))
            verify(field.activeFocus)
            compare(date.shownMonth, 10)
            const arrow = find(date.monthPopup.contentItem, "dateNextMonth")
            mouseClick(arrow)
            compare(date.shownMonth, 11)
            verify(date.monthOpen, "still open")
            verify(field.activeFocus, "the focus stays in the field")
            keyClick(Qt.Key_Tab)
            verify(after.activeFocus)
            verify(!date.monthOpen, "Tab away closes it")
            mouseClick(find(date, "dateButton"))
            verify(date.monthOpen)
            date.visible = false
            verify(!date.monthOpen, "hidden, it closes")
        }

        // Date, then hour, by Tab and digits alone: Tab goes past the button, and into a
        // field the whole text is selected, so that the digits are heard.
        function test_keyboard_alone_date_then_hour() {
            const before = createTemporaryObject(nextComponent, root, { y: 80 })
            const date = createTemporaryObject(dateComponent, root)
            const hour = createTemporaryObject(hourComponent, root, { text: "08:15" })
            const after = createTemporaryObject(nextComponent, root)
            before.KeyNavigation.tab = find(date, "dateText")
            find(date, "dateText").KeyNavigation.tab = hour
            before.forceActiveFocus()
            keyClick(Qt.Key_Tab)
            verify(find(date, "dateText").activeFocus)
            for (const key of "20261225")
                keyClick(key)
            compare(date.date, "2026-12-25")
            compare(find(date, "dateButton").activeFocusOnTab, false, "no Tab stop on the button")
            keyClick(Qt.Key_Tab)
            verify(hour.activeFocus)
            for (const key of "930")
                keyClick(key)
            hour.KeyNavigation.tab = after
            keyClick(Qt.Key_Tab)
            verify(after.activeFocus)
            compare(hour.text, "09:30")
        }

        // Pointer alone, a whole date and time: a day picked gives the hour the focus, and
        // the panel opens there, typing still possible. Calendar, day, hour, minute: four clicks.
        function test_a_day_moves_on_to_the_hour() {
            const hour = createTemporaryObject(hourComponent, root, { text: "08:15" })
            const date = createTemporaryObject(dateComponent, root, { hourField: hour })
            mouseClick(find(date, "dateButton"))
            pickDay(date, 10)
            verify(!date.monthOpen, "the month gone")
            verify(hour.activeFocus, "the focus on the hour")
            verify(hour.panelOpen, "its panel open")
            mouseClick(find(hour.panel.contentItem, "clockHour14"))
            mouseClick(find(hour.panel.contentItem, "clockMinute30"))
            compare(date.date, "2026-11-10")
            compare(hour.text, "14:30")
            keyClick(Qt.Key_Return)
            verify(!hour.panelOpen, "Enter closes it")
        }

        // A day alone is a whole answer beside an empty hour (a task's "No hour"): no panel,
        // no hour made up. A hidden hour (a whole day) is left alone.
        function test_an_empty_or_hidden_hour_stays_closed() {
            const empty = createTemporaryObject(hourComponent, root)
            const date = createTemporaryObject(dateComponent, root, { hourField: empty })
            mouseClick(find(date, "dateButton"))
            pickDay(date, 10)
            verify(empty.activeFocus, "the focus comes")
            verify(!empty.panelOpen, "the panel does not")
            compare(empty.clock, "")

            const hidden = createTemporaryObject(hourComponent, root, { text: "08:15", visible: false })
            const other = createTemporaryObject(dateComponent, root, { hourField: hidden })
            mouseClick(find(other, "dateButton"))
            pickDay(other, 10)
            verify(!hidden.activeFocus)
            verify(!hidden.panelOpen)
        }
    }
}
