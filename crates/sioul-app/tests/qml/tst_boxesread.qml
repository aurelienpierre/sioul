// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Boxes read to come in together (BoxesRead.qml), on a stand-in for Sioul that
// keeps what it is asked and answers when the test says: a code typed by a hand
// scanner, in the field at the top or in any field; each word kept, and shown
// while its answer is on its way; nothing written before ✓, Enter or « Tout
// inscrire »; a code read again asked about; what was read from print marked.
// Made codes, fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1200
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal thingWritten(string token, string answer)
        property var asked: []
        function text(key) { return key }
        function textCounted(key, n) { return n + " " + key }
        function textWith(key, name, value) { return key + ": " + value }
        function supplyAct(token, act, json) {
            mock.asked = mock.asked.concat([Object.assign({ token: token, act: act }, JSON.parse(json))])
        }
        // What was asked, each in short: "set b1 batch L9".
        function said() {
            return mock.asked.filter(a => a.do !== "read").map(a => [a.do, a.box, a.field, a.words, a.what, a.codes ? a.codes.map(c => c.text).join("+") : undefined].filter(w => w !== undefined).join(" "))
        }
        function answer(token, boxes, more) {
            mock.thingWritten(token, JSON.stringify(Object.assign({ kind: "supply", act: "boxes", id: "", problem: "", boxes: boxes }, more || {})))
        }
        function last() {
            return mock.asked[mock.asked.length - 1].token
        }
    }

    function box(id, code, more) {
        return Object.assign({ id: id, code: code, quantity: "1", supply: "", known: "", archived: false, usual_area: "", usual_place: "", usual_category: "", usual_keeps: "" }, more || {})
    }
    readonly property var two: [root.box("b1", "9520123456788", { supply: "balm", known: "Balm", archived: true, usual_keeps: "24 months", usual_area: "household" }), root.box("b2", "9520123456795")]

    Component {
        id: made

        BoxesRead {
            width: 1180
            sioul: mock
            theme: testTheme
            known: [{ ean: "9520123456788" }]
        }
    }

    TextInput {
        id: clip

        visible: false
    }

    TestCase {
        name: "BoxesRead"
        when: windowShown

        function init() {
            mock.asked = []
        }
        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            for (const kid of item.children || []) {
                const found = find(kid, name)
                if (found)
                    return found
            }
            return null
        }
        function shown(boxes) {
            const pile = createTemporaryObject(made, root)
            verify(pile !== null)
            compare(mock.asked[0].do, "read")
            mock.answer(mock.last(), boxes)
            waitForRendering(pile)
            mock.asked = []
            return pile
        }
        function keys(words) {
            for (const key of words)
                keyClick(key)
        }

        // A box whose code a supply has is named by it, and says its usual in pale; the others take a name.
        function test_a_box_says_the_supply_it_is_of() {
            const pile = shown(root.two)
            compare(find(pile, "boxKnown-b1").text, "Balm")
            verify(find(pile, "boxField-b1-name") === null)
            verify(find(pile, "boxField-b2-name").visible)
            compare(find(pile, "boxField-b1-keeps_months").placeholderText, "24 months")
            compare(find(pile, "boxArea-b1").text, "area-filter-household")
            compare(mock.said(), [], "nothing written")
        }

        // A hand scanner: each code and Enter a box more, the caret staying for the next.
        function test_codes_pile_up_in_the_field() {
            const pile = shown([])
            verify(!pile.visible)
            pile.opened = true
            const field = find(pile, "boxesCode")
            field.forceActiveFocus()
            keys("9520123456788")
            keyClick(Qt.Key_Return)
            keys("9520123456795")
            keyClick(Qt.Key_Return)
            compare(mock.said(), ["add 9520123456788", "add 9520123456795"])
            verify(field.activeFocus)
            compare(field.text, "")
            keys("12")
            keyClick(Qt.Key_Return)
            compare(mock.said().length, 2)
            verify(pile.problem !== "")
        }

        // In a field with words, the code is a box more and the words stay as they were.
        function test_a_code_typed_in_a_row_is_a_box_more() {
            const pile = shown(root.two)
            const name = find(pile, "boxField-b2-name")
            name.forceActiveFocus()
            keys("tea")
            keys("9520123456801")
            keyClick(Qt.Key_Return)
            compare(name.text, "tea")
            compare(mock.said().filter(s => !s.startsWith("set")), ["add 9520123456801"])
            compare(mock.said().filter(s => s.startsWith("set")).pop(), "set b2 name tea")
            // Typed by hand, a lot number that reads as a code nobody has is a lot number.
            const batch = find(pile, "boxField-b2-batch")
            batch.forceActiveFocus()
            for (const digit of "9520123456801") {
                keyClick(digit)
                wait(100)
            }
            keyClick(Qt.Key_Return)
            compare(mock.said().pop(), "write b2")
        }

        // The next box scanned with the caret left in a row, whatever holds the field and whatever
        // the code: a box more, nothing written, and the field as it was.
        function test_a_scan_in_a_row_writes_nothing_data() {
            return [{ tag: "a new code after a lot number", field: "batch", was: "K731", scan: "9520123456801" },
                    { tag: "a new code as the lot number", field: "batch", was: "", scan: "9520123456801" },
                    { tag: "a short code after a count", field: "quantity", was: "1", scan: "96385074" },
                    { tag: "a short code after a name", field: "name", was: "Tea", scan: "96385074" },
                    { tag: "a Data Matrix before a count", field: "quantity", was: "1", at: 0, scan: "0109520123456801172810311012" },
                    { tag: "a Data Matrix that says its weight", field: "batch", was: "", scan: "01095201234568013103001250" },
                    { tag: "a Data Matrix", field: "batch", was: "", scan: "0109520123456801172810311012" },
                    { tag: "a Data Matrix after L20260115", field: "batch", was: "L20260115", scan: "0109520123456801172810311012" },
                    { tag: "a Data Matrix after K01", field: "batch", was: "K01", scan: "0109520123456801172810311012" },
                    { tag: "a Data Matrix after K0123", field: "batch", was: "K0123", scan: "0109520123456801172810311012" },
                    { tag: "a Data Matrix with a lot of letters, after words", field: "batch", was: "K7", scan: "0109520123456801172810311012AB" }]
        }
        function test_a_scan_in_a_row_writes_nothing(row) {
            const pile = shown([root.two[0], Object.assign({}, root.two[1], { quantity: "", [row.field]: row.was })])
            const field = find(pile, "boxField-b2-" + row.field)
            field.forceActiveFocus()
            field.cursorPosition = row.at === undefined ? field.text.length : row.at
            keys(row.scan)
            keyClick(Qt.Key_Return)
            compare(mock.said().filter(s => !s.startsWith("set")), ["add " + row.scan])
            compare(field.text, row.was)
            if (row.tag.startsWith("a Data"))
                compare(mock.asked.find(a => a.do === "add").codes[0].format, "DataMatrix")
        }

        // A code scanned over the words selected in a field: they stay, a Data Matrix's as an EAN's.
        function test_a_scan_over_selected_words_keeps_them_data() {
            return [{ tag: "a Data Matrix", scan: "0109520123456801172810311012AB" }, { tag: "an EAN", scan: "9520123456801" }]
        }
        function test_a_scan_over_selected_words_keeps_them(row) {
            const pile = shown([root.two[0], Object.assign({}, root.two[1], { batch: "K731", unchecked: ["batch"] })])
            const field = find(pile, "boxField-b2-batch")
            field.forceActiveFocus()
            field.selectAll()
            keys(row.scan)
            keyClick(Qt.Key_Return)
            compare(field.text, "K731")
            compare(mock.said().filter(s => !s.startsWith("set")), ["add " + row.scan])
            compare(mock.said().filter(s => s.startsWith("set")).pop(), "set b2 batch K731")
            // Typed over by hand, they are replaced.
            field.selectAll()
            keys("L9")
            keyClick(Qt.Key_Return)
            compare(mock.said().pop(), "write b2")
            compare(field.text, "L9")
        }

        // A code that comes in one piece in a field: nothing is written before the person says which it is.
        function test_a_code_in_one_piece_is_asked_about() {
            const pile = shown([root.two[0], Object.assign({}, root.two[1], { batch: "K7" })])
            const field = find(pile, "boxField-b2-batch")
            const paste = () => {
                field.forceActiveFocus()
                field.selectAll()
                clip.text = "9520123456801"
                clip.selectAll()
                clip.copy()
                keySequence(StandardKey.Paste)
                keyClick(Qt.Key_Return)
            }
            paste()
            compare(mock.said().filter(s => !s.startsWith("set")), [])
            tryVerify(() => find(pile, "boxDoubt-b2").visible)
            verify(!find(pile, "boxDoubt-b1").visible)
            waitForRendering(pile)
            mouseClick(find(pile, "boxDoubtBox-b2"))
            compare(mock.said().filter(s => !s.startsWith("set")), ["add 9520123456801"])
            compare(field.text, "K7")
            verify(!find(pile, "boxDoubt-b2").visible)
            compare(mock.said().filter(s => s.startsWith("set")), [], "its words were never changed")
            // Neither ✓, Enter nor the timer goes past the question.
            paste()
            mouseClick(find(pile, "boxWrite-b2"))
            mouseClick(find(pile, "boxesWriteAll"))
            keyClick(Qt.Key_Return)
            wait(500)
            compare(mock.said(), ["add 9520123456801"])
            verify(field.activeFocus)
            compare(field.text, "9520123456801")
            waitForRendering(pile)
            mouseClick(find(pile, "boxDoubtWords-b2"))
            verify(field.activeFocus)
            keyClick(Qt.Key_Return)
            compare(mock.said().slice(-2), ["set b2 batch 9520123456801", "write b2"])
        }

        // Words that could not be kept stay in sight, and the writing takes them with it.
        function test_words_refused_stay_and_go_with_the_writing() {
            const pile = shown(root.two)
            const batch = find(pile, "boxField-b1-batch")
            batch.forceActiveFocus()
            keys("K731")
            keyClick(Qt.Key_Return)
            const asked = mock.asked.slice()
            compare(asked.map(a => a.do), ["set", "write"])
            compare(asked[1].typed, { b1: { batch: "K731" } })
            mock.answer(asked[0].token, root.two, { problem: "full" })
            mock.answer(asked[1].token, root.two, { problem: "full" })
            compare([batch.text, pile.problem], ["K731", "full"])
            mock.asked = []
            mouseClick(find(pile, "boxesWriteAll"))
            compare(mock.asked.map(a => a.do), ["set", "write-all"])
            compare(mock.asked[1].typed, { b1: { batch: "K731" } })
        }

        // Each word goes to be kept a moment later, and when the field is left; typed on while the
        // answer comes, it stays as it is typed.
        function test_words_are_kept_and_never_undone_by_an_answer() {
            const pile = shown(root.two)
            const batch = find(pile, "boxField-b1-batch")
            batch.forceActiveFocus()
            keys("l9")
            tryVerify(() => mock.said().length === 1, 2000)
            compare(mock.said(), ["set b1 batch l9"])
            const token = mock.last()
            keys("x")
            mock.answer(token, [Object.assign({}, root.two[0], { batch: "l9" }), root.two[1]])
            compare(batch.text, "l9x")
            verify(batch.activeFocus)
            find(pile, "boxField-b1-expiry").forceActiveFocus()
            compare(mock.said().pop(), "set b1 batch l9x", "left: kept at once")
            mock.answer(mock.last(), [Object.assign({}, root.two[0], { batch: "l9x" }), root.two[1]])
            compare(batch.text, "l9x")
            compare(Object.keys(pile.typed), [])
            // An answer that could not read the file changes nothing shown.
            pile.reload()
            mock.thingWritten(mock.last(), JSON.stringify({ kind: "supply", act: "boxes", problem: "unreadable" }))
            compare([pile.list.length, pile.problem], [2, "unreadable"])
        }

        // ✓ and Enter write one box, what is typed first; « Tout inscrire » writes them all.
        function test_nothing_is_written_before_it_is_asked() {
            const pile = shown(root.two)
            find(pile, "boxField-b1-batch").forceActiveFocus()
            keys("l9")
            keyClick(Qt.Key_Return)
            compare(mock.said(), ["set b1 batch l9", "write b1"])
            verify(find(pile, "boxField-b2-name").activeFocus, "the next box's first empty field")
            mouseClick(find(pile, "boxWrite-b2"))
            mouseClick(find(pile, "boxesWriteAll"))
            compare(mock.said().slice(2), ["write b2", "write-all"])
            // Another box gone: the caret and its words stay.
            find(pile, "boxField-b2-name").forceActiveFocus()
            keys("te")
            mock.answer("boxes", [root.two[1]])
            waitForRendering(pile)
            compare(find(pile, "boxField-b2-name").text, "te")
            verify(find(pile, "boxField-b2-name").activeFocus)
        }

        // A code read again is asked about; print is marked until it is said right; what is the same
        // is given to the others.
        function test_what_is_to_answer_is_asked() {
            const pile = shown([root.box("b1", "9520123456795", { again: 2, quantity: "1", place: "Shelf" }), root.box("b2", "9520123456801", { expiry: "05/2028", unchecked: ["expiry"] })])
            compare(find(pile, "boxUnits-b1").text, "3 boxes-again-units")
            verify(!find(pile, "boxAgain-b2").visible)
            mouseClick(find(pile, "boxUnits-b1"))
            mouseClick(find(pile, "boxLots-b1"))
            mouseClick(find(pile, "boxSame-b1"))
            verify(find(pile, "boxCheck-b2-expiry").text.endsWith("boxes-check"))
            verify(!find(pile, "boxRight-b1").visible)
            mouseClick(find(pile, "boxRight-b2"))
            mouseClick(find(pile, "boxSpread-b1"))
            verify(!find(pile, "boxSpread-b2").visible, "nothing of it to give")
            mouseClick(find(pile, "boxLeave-b2"))
            compare(mock.said(), ["answer b1 units", "answer b1 lots", "answer b1 box", "checked b2", "spread b1", "leave b2"])
        }

        // On a phone's width, every field is whole.
        function test_a_phone_s_width() {
            const pile = shown(root.two)
            pile.width = 388
            waitForRendering(pile)
            for (const field of ["batch", "expiry", "quantity", "keeps_months", "place", "category"]) {
                const cell = find(pile, "boxField-b2-" + field)
                const at = cell.mapToItem(pile, 0, 0)
                verify(at.x >= 0 && at.x + cell.width <= 388 && cell.width > 100, field + " " + at.x + " " + cell.width)
            }
        }
    }
}
