// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A form's text entry (FormField.qml, FormArea.qml, WordsKept.qml): it shows the words its form
// holds; what its form reads again while one types waits for the end of the typing, the words and
// the caret left as they are; words refused are put back once their form has read its data again.
// And a list of rows with fields (KeptRows.qml, RowKeeper.qml): each row kept as its entry
// changes, moved or removed with it, the field typed in with it. A combo box, a day and an hour
// that stay while their row is read again show what the row then holds. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 600

    // What a form reads, as one whole that each reading replaces.
    property var view: ({ name: "Home", other: 0 })
    property var said: []
    // What a form does with the words given: kept, or refused (nothing read again but the same).
    property bool refuses: false
    function save(words) {
        root.said = root.said.concat([words])
        root.view = { name: root.refuses ? root.view.name : words.trim(), other: root.view.other }
    }

    Column {
        width: parent.width

        FormField {
            id: line

            width: 200
            given: [root.view.name]
            onEditingFinished: root.save(line.text)
        }
        FormArea {
            id: area

            width: 200
            given: [root.view.name]
            onEditingFinished: root.save(area.text)
        }
        TextField {
            id: elsewhere
        }
    }

    // A row read again: its choices, the one chosen, its day, its hour.
    property var row: ({ choices: ["a", "b", "c"], at: 1, day: "2026-10-05", hour: "08:00" })
    readonly property Theme theme: Theme {}
    readonly property var sioulMock: ({ text: key => key, textWith: key => key, textArgs: key => key })

    Column {
        y: 400
        width: parent.width

        PlainComboBox {
            id: choice

            currentIndex: root.row.at
            model: root.row.choices
        }
        PlainComboBox {
            id: loose

            model: root.row.choices
        }
        DateField {
            id: day

            sioul: root.sioulMock
            theme: root.theme
            given: [root.row.day]
        }
        TimeField {
            id: hour

            sioul: root.sioulMock
            theme: root.theme
            given: [root.row.hour]
        }
        ClockField {
            id: clock

            given: [root.row.hour]
        }
    }

    property var list: []
    property int made: 0

    Column {
        y: 300
        width: parent.width

        KeptRows {
            id: rows

            list: root.list
            keyOf: entry => entry.id

            delegate: Row {
                id: row

                required property int index
                required property int rowKey
                readonly property var modelData: rows.entry(row.rowKey)
                readonly property TextField field: words
                readonly property string shown: row.index + ":" + row.modelData.name

                Component.onCompleted: root.made += 1

                TextField {
                    id: words

                    text: row.modelData.name
                    onTextEdited: root.list = root.list.map(e => e.id === row.modelData.id ? { id: e.id, name: words.text } : e)
                }
            }
        }
    }

    TestCase {
        name: "FormField"
        when: windowShown

        function init() {
            elsewhere.forceActiveFocus()
            wait(0)
            root.refuses = false
            root.view = { name: "Home", other: 0 }
            root.said = []
            root.list = []
            root.made = 0
        }

        function readAgain(name) {
            root.view = { name: name, other: root.view.other + 1 }
        }

        function test_what_is_read_waits_for_the_typing_data() {
            return [{ tag: "one line", field: line }, { tag: "several lines", field: area }]
        }
        function test_what_is_read_waits_for_the_typing(data) {
            const field = data.field
            compare(field.text, "Home")
            readAgain("Office")
            compare(field.text, "Office", "at rest: followed")
            field.forceActiveFocus()
            field.cursorPosition = 3
            keyClick("a")
            readAgain("Office")
            keyClick("b")
            readAgain("Garden")
            compare([field.text, field.cursorPosition], ["Offabice", 5])
            elsewhere.forceActiveFocus()
            compare(root.said, ["Offabice"], "saved as typed")
            wait(0)
            compare([field.text, root.view.name], ["Offabice", "Offabice"])
            readAgain("Garden")
            compare(field.text, "Garden", "followed again")
        }

        function test_refused_words_are_put_back() {
            root.refuses = true
            line.forceActiveFocus()
            keyClick("x")
            keyClick(Qt.Key_Return)
            compare(root.said, ["Homex"])
            tryCompare(line, "text", "Home")
            // Spaces alone: the words saved are the same, and shown as saved.
            root.refuses = false
            line.cursorPosition = line.text.length
            keyClick(" ")
            keyClick(Qt.Key_Return)
            tryCompare(line, "text", "Home")
        }

        function test_what_stays_shows_its_row_read_again() {
            compare([choice.currentIndex, day.date, hour.time], [1, "2026-10-05", "08:00"])
            // Chosen here: kept by the form, which reads the row again with other choices.
            choice.incrementCurrentIndex()
            day.date = "2026-10-06"
            hour.time = "09:00"
            root.row = { choices: ["a", "c", "d", "e"], at: 3, day: "2026-10-07", hour: "10:00" }
            compare([choice.currentIndex, choice.currentText], [3, "e"])
            compare([day.date, hour.time], ["2026-10-07", "10:00"])
            root.row = { choices: ["e", "f"], at: 0, day: "", hour: "10:00" }
            compare([choice.currentText, day.date], ["e", ""])
            loose.currentIndex = 1
            root.row = { choices: ["g", "h"], at: 1, day: "", hour: "10:00" }
            compare([choice.currentText, loose.currentText], ["h", "g"], "no choice bound: the first")
        }

        // Refused, which changes nothing in the form: the day and the hour saved are shown again. One
        // half typed stays until its field is left.
        function test_a_day_and_an_hour_refused_are_put_back() {
            root.row = { choices: ["a"], at: 0, day: "2026-10-05", hour: "08:00" }
            day.date = "2026-10-06"
            hour.time = "09:00"
            clock.text = "09:00"
            root.row = Object.assign({}, root.row)
            compare([day.date, hour.time, clock.text], ["2026-10-05", "08:00", "08:00"])
            clock.forceActiveFocus()
            clock.selectAll()
            keyClick("1")
            keyClick("4")
            root.row = { choices: ["a"], at: 0, day: "2026-10-05", hour: "10:00" }
            compare(clock.clock, "14:00", "what is typed stays")
            elsewhere.forceActiveFocus()
            tryCompare(clock, "text", "10:00", 1000, "nothing kept it: its form's own is shown")
            root.row = { choices: ["a", "b", "c"], at: 1, day: "2026-10-05", hour: "08:00" }
        }

        function at(index) {
            return rows.itemAt(index)
        }
        function shown() {
            const out = []
            for (let i = 0; i < rows.count; ++i)
                out.push(at(i).shown)
            return out
        }

        function test_a_row_is_kept_as_its_entry_changes() {
            root.list = [{ id: "a", name: "A" }, { id: "b", name: "B" }, { id: "c", name: "C" }]
            compare(shown(), ["0:A", "1:B", "2:C"])
            compare(root.made, 3)
            const b = at(1)
            b.field.forceActiveFocus()
            b.field.cursorPosition = 1
            for (const key of ["x", "y"]) {
                keyClick(key)
                verify(b.field.activeFocus && at(1) === b, "the same row, its field with the keyboard")
            }
            compare(shown(), ["0:A", "1:Bxy", "2:C"])
            // Another device adds one, takes one, moves the rest, while one types.
            root.list = [{ id: "d", name: "D" }, { id: "c", name: "C" }, { id: "b", name: "Bxy" }]
            compare(shown(), ["0:D", "1:C", "2:Bxy"])
            verify(at(2) === b && b.field.activeFocus && b.field.cursorPosition === 3)
            compare(root.made, 4, "one made, for the new entry")
            root.list = [{ id: "c", name: "C" }]
            compare(shown(), ["0:C"])
            root.list = []
            compare(rows.count, 0)
        }
    }
}
