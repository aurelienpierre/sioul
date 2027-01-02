// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Hours ▸ Time for you (SettingRow.qml's "foryou" kind,
// ForYouSettings.qml; docs/areas.md, "Time for you") on a stand-in for Sioul,
// at a computer's width and at a phone's (412): its sentence and its reason
// once; each time for you a card with its words, its hours, its days and its
// two words; a change saved over the list as shown; "Keep a time" opens an
// empty card, kept once both hours read, never before; removing one; nothing
// wider than the row. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 1344
    height: 1400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var asked: []
        property string answer: ""

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textArgs(key, args) { return key }
        function forYouDay(json) { mock.asked = mock.asked.concat([JSON.parse(json)]); return mock.answer }
    }

    Component {
        id: menuComponent

        ForYouMenu {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: moveComponent

        ForYouMove {
            sioul: mock
            theme: testTheme
        }
    }

    readonly property var setting: ({ key: "for_you", kind: "foryou", label: "set-for-you", help: "set-for-you-help", group: "Time for you", section: "hours", choices: [], min: 0, max: 0, step: 1, unit: "", value: [
        { id: "m", name: "Music", from: "18:00", to: "19:30", days: [true, true, true, true, true, false, false], before: true, opening: false, open: "" }
    ] })

    property var saved: null

    Component {
        id: rowComponent

        SettingRow {
            width: root.width
            sioul: mock
            theme: testTheme
            setting: root.setting
            // In Settings, whose own pending values hold what was asked (PendingSettings.qml): the
            // row keeps none of its own (review 12 R12-5), and shows the files' list here.
            pending: ({})
            onSave: (key, value, shown) => root.saved = { key: key, value: value, shown: shown }
        }
    }

    function all(item, test, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (test(child))
                out.push(child)
            root.all(child, test, out)
        }
        return out
    }

    function named(item, name) {
        return root.all(item, c => c.objectName === name && c.visible)
    }

    TestCase {
        name: "ForYou"
        when: windowShown

        function init() {
            root.saved = null
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            root.width = 412
            const row = createTemporaryObject(rowComponent, root)
            waitForRendering(row)
            // Another device's change is read again after each key.
            let n = 0
            const again = () => {
                n += 1
                row.setting = Object.assign({}, root.setting, { value: root.setting.value.map(v => Object.assign({ moved: n }, v)) })
            }
            compare(FormWalk.typingLost(this, 3, () => [row], { between: again }), [])
        }

        function test_times_for_you_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        function test_times_for_you(data) {
            root.width = data.width
            const row = createTemporaryObject(rowComponent, root)
            waitForRendering(row)
            // Its sentence, then the reason, once; no second title over the block.
            compare(root.named(row, "forYouAbout")[0].text, "set-for-you-help")
            compare(root.named(row, "forYouReason")[0].text, "for-you-reason")
            compare(root.all(row, c => c.visible && c.text === "set-for-you").length, 0, "the heading says it already")
            // One card: its words, its hours, its days.
            compare(root.named(row, "forYouCard").length, 1)
            compare(root.named(row, "forYouName")[0].text, "Music")
            compare(root.named(row, "forYouFrom")[0].text, "18:00")
            compare(root.named(row, "forYouTo")[0].text, "19:30")
            const days = root.named(row, "forYouDay")
            compare(days.length, 7)
            verify(days[0].checked && !days[5].checked, "Mondays, not Saturdays")
            verify(root.named(row, "forYouBefore")[0].checked && !root.named(row, "forYouOpening")[0].checked)
            // A change: saved over the list as shown.
            mouseClick(days[5])
            compare(root.saved.key, "for_you")
            compare(root.saved.value[0].days[5], true)
            compare(root.saved.shown[0].days[5], false, "with what the block showed")
            mouseClick(root.named(row, "forYouOpening")[0])
            compare(root.saved.value[0].opening, true)
            // What its words open: none yet, said; chosen among what Sioul keeps.
            compare(root.named(row, "forYouOpens")[0].text, "for-you-opens-none")
            verify(root.named(row, "forYouChoose").length === 1 && root.named(row, "forYouOpensClear").length === 0)
            // Keep a time: an empty card, nothing saved until both hours read.
            root.saved = null
            mouseClick(root.named(row, "forYouAdd")[0])
            const fresh = root.named(row, "forYouNew")
            compare(fresh.length, 1)
            verify(root.named(row, "forYouAdd").length === 0, "one at a time")
            const from = root.all(fresh[0], c => c.objectName === "forYouFrom")[0]
            from.forceActiveFocus()
            from.text = "07:00"
            from.editingFinished()
            compare(root.saved, null, "its end not said yet: nothing kept")
            const to = root.all(fresh[0], c => c.objectName === "forYouTo")[0]
            to.forceActiveFocus()
            to.text = "8:00"
            to.editingFinished()
            verify(root.saved !== null, "both hours read: kept")
            compare(root.saved.value.length, 2)
            compare(root.saved.value[1].from, "07:00")
            compare(root.saved.value[1].to, "08:00")
            compare(root.saved.value[1].before, true, "the word before, on by default")
            compare(root.saved.value[1].opening, false, "the opening's, off by default")
            // Removed: the list without it.
            mouseClick(root.named(row, "forYouRemove")[0])
            compare(root.saved.value.length, 0)
            const wide = root.all(row, c => c.visible && c.width > 0 && c.mapToItem(row, 0, 0).x + c.width > row.width + 1)
            compare(wide.length, 0, "nothing wider than the row")
        }

        // The band's menu (docs/areas.md, "Time for you"): moved today or that day, put back
        // once changed, taken out of the day, its usual time; each says what was chosen.
        function test_the_band_s_menu() {
            const menu = createTemporaryObject(menuComponent, root)
            const band = { kind: "for-you", owner: "for-you:m", itemId: "for-you:2096-10-01/m", certainty: "usual", address: "", line: "Music" }
            let acted = [], moved = 0, usual = 0
            menu.acted.connect(a => acted.push(a))
            menu.moveAsked.connect(() => moved++)
            menu.usualAsked.connect(() => usual++)
            menu.show(band, true)
            const item = name => root.all(menu.contentItem, c => c.objectName === name)[0] || menu.itemAt(Array.from({ length: menu.count }, (_, i) => i).find(i => menu.itemAt(i).objectName === name))
            compare(item("forYouMove").text, "for-you-move")
            compare(item("forYouOff").text, "need-remove-today")
            verify(!item("forYouBack").visible, "as usual: nothing to put back")
            item("forYouOff").triggered()
            item("forYouMove").triggered()
            item("forYouUsual").triggered()
            compare(acted, ["off"])
            compare([moved, usual], [1, 1])
            menu.close()
            menu.show(Object.assign({}, band, { certainty: "that-day" }), false)
            compare(item("forYouMove").text, "for-you-move-day")
            compare(item("forYouOff").text, "need-remove-day")
            verify(item("forYouBack").visible, "changed that day: put back")
            item("forYouBack").triggered()
            compare(acted, ["off", "back"])
            menu.close()
            // Its words open what the person gave them.
            let opened = []
            menu.openAsked.connect(a => opened.push(a))
            verify(!item("forYouOpen").visible, "nothing given: nothing to open")
            menu.show(Object.assign({}, band, { address: "sioul:note/music.md" }), true)
            verify(item("forYouOpen").visible)
            compare(item("forYouOpen").text, "for-you-open:Music")
            item("forYouOpen").triggered()
            compare(opened, ["sioul:note/music.md"])
            menu.close()
        }

        // Moved that day: both hours asked; what went wrong said under them, the form left open.
        function test_the_band_moved_that_day_data() {
            return [{ tag: "computer", width: 1344 }, { tag: "phone", width: 412 }]
        }

        function test_the_band_moved_that_day(data) {
            root.width = data.width
            mock.asked = []
            const form = createTemporaryObject(moveComponent, root)
            form.ask("for-you:m", "2096-10-01")
            tryVerify(() => form.opened, 2000)
            // By keys, an hour half typed is said, never sent as another (« 204 » as 02:04).
            for (const key of "1900")
                keyClick(key)
            keyClick(Qt.Key_Tab)
            for (const key of "204")
                keyClick(key)
            keyClick(Qt.Key_Return)
            compare(mock.asked, [])
            verify(form.opened && form.problem.indexOf("health-take-unreadable") === 0, form.problem)
            form.ask("for-you:m", "2096-10-01")
            const from = root.all(form.contentItem, c => c.objectName === "forYouMoveFrom")[0]
            const to = root.all(form.contentItem, c => c.objectName === "forYouMoveTo")[0]
            const go = root.all(form.contentItem, c => c.objectName === "forYouMoveDo")[0]
            verify(!go.enabled, "both hours asked first")
            from.text = "20:00"
            to.text = "21:30"
            verify(go.enabled)
            mock.answer = "for-you-times-wrong"
            mouseClick(go)
            compare(mock.asked[0], { key: "for-you:m", date: "2096-10-01", action: "move", from: "20:00", to: "21:30" })
            verify(form.opened, "left open")
            compare(root.all(form.contentItem, c => c.objectName === "forYouMoveProblem" && c.visible)[0].text, "for-you-times-wrong")
            mock.answer = ""
            mouseClick(go)
            tryVerify(() => !form.opened, 2000, "moved: closed")
            verify(form.width <= root.width, "within the window")
        }

        // None yet: the sentence, the reason and "Keep a time"; Sioul proposes none.
        // Review 23: a row that changes nothing as things stand (the hours of « Ménage » with no work or
        // admin hours) is greyed, with no sentence added; any other row is not.
        function test_an_idle_row_is_greyed() {
            const idle = createTemporaryObject(rowComponent, root, { setting: { key: "window.household", kind: "windows", label: "set-windows-household", help: "set-windows-household-help", group: "", section: "hours", choices: [], min: 0, max: 0, step: 1, unit: "", value: [], idle: true } })
            waitForRendering(idle)
            verify(!idle.enabled && idle.opacity < 1, "greyed")
            const busy = createTemporaryObject(rowComponent, root)
            waitForRendering(busy)
            verify(busy.enabled && busy.opacity === 1)
        }

        // A week of hours: a start typed that puts its range after the next one; the end typed
        // then is this range's, and the other one keeps its own.
        function test_an_end_typed_after_its_start_is_its_range_s() {
            const hours = value => ({ key: "window.admin", kind: "windows", label: "set-windows-admin", help: "", group: "", section: "hours", choices: [], min: 0, max: 0, step: 1, unit: "", value: value })
            const row = createTemporaryObject(rowComponent, root, { setting: hours([{ day: "monday", start: "09:00", end: "12:00", minutes: 0 }, { day: "monday", start: "14:00", end: "18:00", minutes: 0 }]) })
            waitForRendering(row)
            const fields = () => root.all(row, c => c instanceof ClockField && c.visible)
            compare(fields().map(f => f.text), ["09:00", "12:00", "14:00", "18:00"])
            const from = fields()[0], to = fields()[1]
            from.forceActiveFocus()
            from.text = "19:00"
            from.editingFinished()
            row.setting = hours(root.saved.value)
            compare(fields().length, 4)
            verify(from.activeFocus, "the row is the same")
            to.forceActiveFocus()
            to.text = "21:00"
            to.editingFinished()
            compare(root.saved.value.map(w => w.start + " " + w.end), ["14:00 18:00", "19:00 21:00"])
        }

        // Where a range is usually spent (docs/tasks.md, "Where a task can be done"): chosen among the
        // person's places, kept when the range's hours change; not offered before a place is declared.
        function test_a_range_says_where_it_is_usually_spent() {
            const places = [{ value: "", label: "Not said" }, { value: "me/h", label: "Home" }, { value: "me/w", label: "Workshop" }]
            const hours = (value, choices) => ({ key: "window", kind: "windows", label: "set-windows", help: "", group: "", section: "hours", choices: choices, min: 0, max: 0, step: 1, unit: "", value: value })
            const week = [{ day: "monday", start: "09:00", end: "12:00", minutes: 0, place: "me/h" }, { day: "tuesday", start: "09:00", end: "12:00", minutes: 0 }]
            const row = createTemporaryObject(rowComponent, root, { setting: hours(week, places) })
            waitForRendering(row)
            const boxes = () => root.named(row, "hoursPlace").filter(b => b.visible)
            compare(boxes().map(b => b.displayText), ["Home", "Not said"])
            const from = root.all(row, c => c instanceof ClockField && c.visible)[0]
            from.text = "10:00"
            from.editingFinished()
            compare(root.saved.value.map(w => [w.start, w.place || ""].join(" ")), ["10:00 me/h", "09:00 "], "its place stays")
            row.setting = hours(root.saved.value, places)
            boxes()[1].activated(2)
            compare(root.saved.value.map(w => w.place || ""), ["me/h", "me/w"])
            row.setting = hours(week, [])
            compare(boxes().length, 0)
        }

        function test_none_yet() {
            const before = root.setting
            const row = createTemporaryObject(rowComponent, root, { setting: { key: "for_you", kind: "foryou", label: "set-for-you", help: "set-for-you-help", group: "", section: "hours", choices: [], min: 0, max: 0, step: 1, unit: "", value: [] } })
            waitForRendering(row)
            compare(root.named(row, "forYouCard").length, 0)
            compare(root.named(row, "forYouAdd").length, 1)
            compare(root.named(row, "forYouNew").length, 0, "no card until asked")
        }
    }
}
