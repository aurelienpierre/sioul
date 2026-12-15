// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Work now" in the status line (StatusLine.qml; docs/areas.md, "Work now"),
// on a stand-in for Sioul: offered during a meal, in Free time and in the
// evening, on a computer's width and a phone's, one press asking it; not
// offered when the moment says it does not apply (work's hours, sleep, a
// pause, on already). Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 200

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property string undoLine: ""
        property int worked: 0
        function text(key) { return key }
        function textWith(key, name, value) { return key + ": " + value }
        function textArgs(key, args) { return key }
        function textCounted(key, n) { return key }
        function workNow() { mock.worked += 1 }
        function weather() { return "{}" }
        function reach() { return "{}" }
    }

    QtObject {
        id: shell

        property bool compact: false
        property var moment: ({ quiet: true, sleep: false, time: "meals", reason: "meal", line: "Meal until 13:00.", work_now_until: "13:00" })
        property var offer: ({ kind: "", line: "", button: "" })
        property var pauses: ({ nothing: false, usual_end: "", moved_end: "", can_keep: false })
        property var undoMore: null
        property var everyDay: null
        property string lastDone: ""
        property string lastDoneSaid: ""
        property var lastDoneSupplies: null
        property string freeSaid: ""
        property var menuAt: null
    }

    Component {
        id: lineComponent

        StatusLine {
            width: root.width
            height: 36
            window: shell
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "WorkNow"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            for (let i = 0; i < (item.children || []).length; ++i)
                all(item.children[i], test, found)
            return found
        }

        function button(line) {
            return all(line, i => i.objectName === "workNow")[0]
        }

        // A time for you (docs/areas.md, "Time for you"): "Work now" is the one press that goes over
        // it, said so; the extensions of work are not offered during it, and before it each one that
        // would run into it says where it stops, "Work until 18:00, then time for you".
        function test_a_time_for_you_holds_as_a_meal_holds() {
            for (const compact of [false, true]) {
                shell.compact = compact
                mock.worked = 0
                shell.moment = { quiet: true, sleep: false, time: "leisure", reason: "for-you", line: "Time for you: Music.", work_now_until: "19:30", dnd: { reach_tonight: 0 } }
                const line = createTemporaryObject(lineComponent, root)
                waitForRendering(line)
                const press = button(line)
                verify(press.visible, "offered")
                compare(press.text, "mode-work-now-for-you")
                press.chosen()
                compare(mock.worked, 1)
                line.openModeMenu()
                const menu = all(line, i => i.item !== undefined && i.item !== null && i.item.itemAt !== undefined)[0].item
                const items = []
                for (let i = 0; i < menu.count; i++) {
                    if (menu.itemAt(i).visible && /^mode-work-(30|60|120|240)$|^mode-work-until-tonight|^mode-work-then/.test(String(menu.itemAt(i).text)))
                        items.push(menu.itemAt(i))
                }
                compare(items.length, 0, "no extension during it")
                menu.close()
                line.destroy()
            }
            shell.compact = false
            // Before it: an hour more runs into it at 18:00 (in 30 minutes); half an hour more stops short of it.
            const at = Math.floor(Date.now() / 1000) + 40 * 60
            shell.moment = { quiet: true, sleep: false, time: "admin", reason: "admin-time", line: "", work_now_until: "", for_you_next: { at: at, said: "18:00" }, dnd: { reach_tonight: 0 } }
            const line = createTemporaryObject(lineComponent, root)
            waitForRendering(line)
            verify(line.forYouBefore(at + 60) && !line.forYouBefore(at - 60))
            line.openModeMenu()
            const menus = all(line, i => i.item !== undefined && i.item !== null && i.item.itemAt !== undefined)
            verify(menus.length > 0, "its menu made")
            const menu = menus[0].item
            const texts = []
            for (let i = 0; i < menu.count; i++)
                texts.push(String(menu.itemAt(i).text))
            verify(texts.indexOf("mode-work-then-for-you: 18:00") >= 0, "an hour more says where it stops: " + texts)
            verify(texts.indexOf("mode-work-30") >= 0, "half an hour more as usual: " + texts)
            menu.close()
        }

        function test_work_now_is_one_press_whenever_it_applies() {
            for (const compact of [false, true]) {
                shell.compact = compact
                mock.worked = 0
                for (const moment of [
                    { quiet: true, sleep: false, time: "meals", reason: "meal", line: "Meal until 13:00.", work_now_until: "13:00" },
                    { quiet: true, sleep: false, time: "leisure", reason: "free-time", line: "Free time.", work_now_until: "22:00" },
                    { quiet: true, sleep: false, time: "leisure", reason: "evening", line: "Leisure until 22:00.", work_now_until: "22:00" }
                ]) {
                    shell.moment = moment
                    const line = createTemporaryObject(lineComponent, root)
                    waitForRendering(line)
                    const press = button(line)
                    verify(press !== undefined && press.visible, (compact ? "phone, " : "computer, ") + moment.reason + ": offered")
                    press.chosen()
                    line.destroy()
                }
                compare(mock.worked, 3, "one press each")
            }
            shell.compact = false
            for (const moment of [
                { quiet: false, sleep: false, time: "work", reason: "working", line: "", work_now_until: "" },
                { quiet: true, sleep: true, time: "sleep", reason: "sleep", line: "Sleep.", work_now_until: "" },
                { quiet: false, sleep: false, time: "work", reason: "work-now", line: "Work shown until 13:00.", work_now: true, work_now_until: "" }
            ]) {
                shell.moment = moment
                const line = createTemporaryObject(lineComponent, root)
                waitForRendering(line)
                verify(!button(line).visible, moment.reason + ": not offered")
            }
        }
    }
}
