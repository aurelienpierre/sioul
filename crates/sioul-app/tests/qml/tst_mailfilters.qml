// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The editor of a mail filter (MailFilters.qml), on a stand-in for Sioul that keeps the list it is
// given: every field of its conditions and its actions typed in key by key, each kind of value
// (words, a size, a day, two days, an hour, two hours, the days of the week), none losing the
// keyboard as the filter is saved; the days ticked one after the other, each kept. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 1200

    Theme {
        id: testTheme

        compact: true
        touch: true
    }

    readonly property var days: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]

    function condition(field, test, value, until) {
        return { field: field, test: test, value: value, until: until || "" }
    }

    // Made up: no real address.
    QtObject {
        id: mock

        property var filters: []

        signal mailFiltersFound(string found)

        property string status: ""

        function text(key) { return key === "qt-locale" ? "en_GB" : key }
        function textWith(key, name, value) { return key + ":" + value }
        function viewFlag(name) { return false }
        function mailFilterSaid(draft) { return JSON.stringify({ said: "", problem: "", only: "" }) }
        function setMailFilters(list, read) {
            mock.filters = JSON.parse(list)
            return ""
        }
        function mailFilters() {
            const test = (id, value) => ({ id: id, label: id, value: value })
            return JSON.stringify({
                accounts: [{ id: "a", label: "you@example.org" }, { id: "b", label: "you@example.net" }],
                folders: [{ name: "Lists", accounts: ["a", "b"] }, { name: "Bills", accounts: ["a"] }],
                form: {
                    fields: [{ id: "from", label: "From", tests: [test("contains", "text"), test("not", "text")] }, { id: "size", label: "Size", tests: [test("above", "size"), test("under", "size")] },
                             { id: "date", label: "Date", tests: [test("after", "date"), test("between", "dates")] }, { id: "hour", label: "Hour", tests: [test("from", "time"), test("within", "times")] },
                             { id: "weekday", label: "Day", tests: [test("is", "days"), test("any", "nothing")] }],
                    actions: [{ id: "move", label: "Move" }, { id: "keyword", label: "Keyword" }],
                    days: root.days.map(d => ({ id: d.toLowerCase(), label: d })), kinds: [{ id: "list", label: "A list" }], who: [{ id: "known", label: "Known" }]
                },
                filters: mock.filters
            })
        }
    }

    Component {
        id: made

        MailFilters {
            width: 380
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "MailFilters"
        when: windowShown

        function opened(conditions) {
            mock.filters = [{ name: "Lists", enabled: true, accounts: [], any: false, stop: false, said: "", problem: "", only: "", conditions: conditions, actions: [{ do: "keyword", name: "later" }, { do: "move", name: "Lists" }] }]
            const filters = createTemporaryObject(made, root)
            filters.open(0)
            waitForRendering(filters)
            return filters
        }

        function test_typing_keeps_every_field() {
            const filters = opened([root.condition("from", "contains", "news"), root.condition("size", "above", "10"), root.condition("date", "after", "2096-10-01"),
                                    root.condition("date", "between", "2096-10-01", "2096-10-02"), root.condition("hour", "from", "08:00"), root.condition("hour", "within", "08:00", "10:00")])
            compare(FormWalk.typingLost(this, 20, () => [filters]), [])
            compare(mock.filters[0].conditions.length, 6)
            compare(mock.filters[0].name, "Listsabc", "saved as typed")
        }

        // An hour half typed is said, and the one kept shown again: never completed.
        function test_an_hour_half_typed_is_never_completed() {
            const filters = opened([root.condition("hour", "within", "08:00", "10:00")])
            const shown = words => FormWalk.shown(filters, i => FormWalk.isField(i) && i.text === words)[0]
            for (const [held, kept] of [["08:00", ["08:00", "10:00"]], ["10:00", ["08:00", "10:00"]]]) {
                const field = shown(held)
                for (const typed of ["18:3", "18:", "18h3"]) {
                    mock.status = ""
                    field.forceActiveFocus()
                    field.selectAll()
                    for (const key of typed)
                        keyClick(key)
                    keyClick(Qt.Key_Return)
                    compare([mock.filters[0].conditions[0].value, mock.filters[0].conditions[0].until], kept, typed)
                    compare(field.text, held)
                    compare(mock.status, "health-take-unreadable:" + typed)
                }
            }
            const field = shown("08:00")
            field.forceActiveFocus()
            field.selectAll()
            for (const key of "18h")
                keyClick(key)
            keyClick(Qt.Key_Return)
            compare(mock.filters[0].conditions[0].value, "18h")
        }

        // One kept in an older shape, passed through untouched: nothing said, nothing changed.
        function test_an_hour_kept_in_an_older_shape_is_passed_through() {
            const filters = opened([root.condition("hour", "from", "8:5")])
            const field = FormWalk.shown(filters, i => FormWalk.isField(i) && i.text === "8:5")[0]
            mock.status = ""
            field.forceActiveFocus()
            keyClick(Qt.Key_Tab)
            verify(!field.activeFocus)
            compare([mock.status, mock.filters[0].conditions[0].value, field.text], ["", "8:5", "8:5"])
        }

        function filterOf(name) {
            return { name: name, enabled: true, accounts: [], any: false, stop: false, said: name, problem: "", only: "", conditions: [root.condition("from", "contains", name)], actions: [{ do: "move", name: "Lists" }] }
        }
        // Three filters, the second open, « x » typed after its name.
        function typingIn() {
            mock.filters = ["one", "two", "three"].map(filterOf)
            const filters = createTemporaryObject(made, root)
            filters.open(1)
            waitForRendering(filters)
            const field = FormWalk.shown(filters, i => FormWalk.isField(i) && i.text === "two")[0]
            field.forceActiveFocus()
            keyClick(Qt.Key_End)
            keyClick("x")
            return filters
        }
        // Another filter opened by its words, which take no keyboard, or this one closed or moved:
        // what was being typed is its own.
        function test_what_is_typed_is_its_own_filter_s_data() {
            return [{ tag: "another opened", go: f => f.open(2), names: ["one", "twox", "three"], editing: 2 },
                    { tag: "closed", go: f => f.close(), names: ["one", "twox", "three"], editing: -1 },
                    { tag: "another moved", go: f => f.move(0, 1), names: ["twox", "one", "three"], editing: -1 },
                    { tag: "itself moved", go: f => f.move(1, 1), names: ["one", "three", "twox"], editing: -1 }]
        }
        function test_what_is_typed_is_its_own_filter_s(row) {
            const filters = typingIn()
            row.go(filters)
            compare(mock.filters.map(f => f.name), row.names)
            compare(filters.editing, row.editing)
        }
        // Another device's filter added above, seen as the list is read again: the editor and the
        // words stay with their filter, and are saved on it.
        function test_the_open_filter_is_found_again() {
            const filters = typingIn()
            mock.filters = [filterOf("new")].concat(mock.filters)
            filters.read()
            compare(filters.editing, 2)
            keyClick("y")
            filters.close()
            compare(mock.filters.map(f => f.name), ["new", "one", "twoxy", "three"])
            filters.open(2)
            mock.filters = mock.filters.filter(f => f.name !== "twoxy")
            filters.read()
            compare(filters.editing, -1, "removed elsewhere: its editor closes")
        }

        function test_days_ticked_one_after_the_other_are_all_kept() {
            const filters = opened([root.condition("weekday", "is", "")])
            const days = FormWalk.shown(filters, i => i.checkable === true && mockDay(i.text) >= 0)
            compare(days.length, 7)
            for (const at of [0, 2, 4]) {
                days[at].forceActiveFocus()
                mouseClick(days[at])
                verify(days[at].checked && days[at].activeFocus, "ticked, the same day")
            }
            compare(days.map(d => d.checked), [true, false, true, false, true, false, false])
            compare(mock.filters[0].conditions[0].value, "mon,wed,fri")
        }
        function mockDay(words) {
            return root.days.indexOf(words)
        }
    }
}
