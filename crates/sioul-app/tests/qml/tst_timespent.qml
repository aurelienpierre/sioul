// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Temps passé » (TimeSpent.qml; tasks-availability §4.5, §6.5), on a
// stand-in for Sioul: opened from the minutes « Fait » said, « + 5 » and
// « − 5 » change them, Enter keeps them with the line « Ce qui a été fait »
// (`correctDone`, off the window's thread), Escape leaves and writes nothing.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 900
    height: 700

    App.Theme {
        id: testTheme
    }

    App.Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    QtObject {
        id: mock

        property var kept: []

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function correctDone(uid, minutes, did) { mock.kept = mock.kept.concat([[uid, minutes, did]]) }
    }

    Rectangle {
        id: anchorItem

        x: 20
        y: 600
        width: 80
        height: 28
    }

    Component {
        id: spentComponent

        App.TimeSpent {
            sioul: mock
            theme: testTheme
            anchor: anchorItem
        }
    }

    TestCase {
        name: "TimeSpent"
        when: windowShown

        function init() {
            mock.kept = []
        }

        function child(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            for (let i = 0; i < (item.children || []).length; ++i) {
                const found = child(item.children[i], name)
                if (found)
                    return found
            }
            return null
        }

        function test_enter_keeps_the_minutes_and_the_line() {
            const spent = createTemporaryObject(spentComponent, root)
            spent.ask("zz-shop", 20)
            tryVerify(() => spent.opened)
            compare(child(spent.column, "timeSpentMinutes").text, "done-minutes-measured:20")
            child(spent.column, "timeSpentMore").clicked()
            child(spent.column, "timeSpentMore").clicked()
            child(spent.column, "timeSpentLess").clicked()
            compare(spent.shown, 25)
            const did = child(spent.column, "timeSpentDid")
            did.forceActiveFocus()
            did.text = "Zz bread and milk"
            keyClick(Qt.Key_Return)
            compare(mock.kept, [["zz-shop", 25, "Zz bread and milk"]])
            tryVerify(() => !spent.opened)
        }

        // Measured minutes left as they were are not sent: what was done alone is. About its
        // estimate, « Garder » says them. The title names the day, or a routine's turn.
        function test_minutes_left_as_they_were_are_not_sent() {
            const spent = createTemporaryObject(spentComponent, root)
            const title = () => Array.from(spent.column.children).find(c => String(c.text).startsWith("done-")).text
            const kept = (minutes, measured, turn, more) => {
                mock.kept = []
                spent.ask("zz-shop", minutes, measured, turn)
                tryVerify(() => spent.opened)
                if (more)
                    child(spent.column, "timeSpentMore").clicked()
                child(spent.column, "timeSpentDid").text = "Zz bread"
                child(spent.column, "timeSpentKeep").clicked()
                tryVerify(() => !spent.visible)
                return mock.kept
            }
            compare(kept(1500, true, false, false), [["zz-shop", 0, "Zz bread"]])
            compare(title(), "done-day-title")
            compare(kept(3, true, true, false), [["zz-shop", 0, "Zz bread"]])
            compare(title(), "done-time-title")
            compare(kept(20, true, false, true), [["zz-shop", 25, "Zz bread"]])
            compare(kept(20, false, false, false), [["zz-shop", 20, "Zz bread"]], "about its estimate: said")
        }

        function test_escape_writes_nothing() {
            const spent = createTemporaryObject(spentComponent, root)
            spent.ask("zz-call", 0)
            tryVerify(() => spent.opened)
            compare(spent.shown, 5, "no estimate: five minutes to start from")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !spent.opened)
            compare(mock.kept, [], "nothing written")
        }

        // On a phone, opened the first time or again after a line was typed: no field holds the
        // focus, which would raise the keyboard over the minutes. On a computer, the line has it.
        function test_on_a_phone_its_field_waits_for_a_touch() {
            const spent = createTemporaryObject(spentComponent, root)
            spent.ask("zz-shop", 20)
            tryVerify(() => child(spent.column, "timeSpentDid").activeFocus)
            spent.close()
            tryVerify(() => !spent.visible)
            spent.theme = phoneTheme
            const did = child(spent.column, "timeSpentDid")
            for (let time = 0; time < 2; ++time) {
                spent.ask("zz-shop", 20)
                tryVerify(() => spent.opened)
                wait(20)
                verify(!did.activeFocus, "time " + time)
                did.forceActiveFocus()
                verify(did.activeFocus)
                spent.close()
                tryVerify(() => !spent.visible)
            }
        }
    }
}
