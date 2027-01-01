// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Après… » (AfterChooser.qml; tasks-availability §6.4, T7), on a stand-in
// for Sioul: what is still to come today, each with its end, one press
// chooses it (`notNowUntil`, off the window's thread); an hour typed reads as
// today's; Escape leaves and writes nothing. Invented events.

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

    QtObject {
        id: mock

        property var chosen: []

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function laterChoices() {
            return JSON.stringify([{ after: "sioul:event/zz-oven", after_start: 0, from: 1798020000, title: "Zz oven" }, { after: "need:meal:0", after_start: 0, from: 1798030000, title: "later-after-meal" }])
        }
        function notNowUntil(uid, until) { mock.chosen = mock.chosen.concat([[uid, JSON.parse(until)]]) }
    }

    Rectangle {
        id: anchorItem

        width: 80
        height: 28
    }

    Component {
        id: chooserComponent

        App.AfterChooser {
            sioul: mock
            theme: testTheme
            anchor: anchorItem
        }
    }

    TestCase {
        name: "AfterChooser"
        when: windowShown

        function init() {
            mock.chosen = []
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

        function test_one_press_chooses_what_is_still_to_come() {
            const chooser = createTemporaryObject(chooserComponent, root)
            chooser.ask("zz-shop")
            tryVerify(() => chooser.opened)
            compare(chooser.choices.length, 2)
            const first = child(chooser.column, "afterChoice:0")
            verify(first !== null)
            verify(first.text.indexOf("task-back-after-row:Zz oven") === 0, first.text)
            first.clicked()
            compare(mock.chosen.length, 1)
            compare(mock.chosen[0][0], "zz-shop")
            compare(mock.chosen[0][1].after, "sioul:event/zz-oven")
            compare(mock.chosen[0][1].from, 1798020000)
            tryVerify(() => !chooser.opened)
        }

        function test_an_hour_reads_as_today_s() {
            const chooser = createTemporaryObject(chooserComponent, root)
            const at = new Date(chooser.hourToday("9h30") * 1000)
            compare([at.getHours(), at.getMinutes()], [9, 30])
            verify(chooser.hourToday("16:00") > 0)
            compare(chooser.hourToday("25:00"), 0)
            compare(chooser.hourToday("20:4"), 0, "half typed")
            verify(chooser.hourToday("16h") > 0)
            compare(chooser.hourToday("soon"), 0)
            chooser.ask("zz-call")
            tryVerify(() => chooser.opened)
            keyClick(Qt.Key_Escape)
            compare(mock.chosen, [], "nothing written")
        }

        // Opened again after an hour was typed: the field holds no focus, so that no phone's
        // keyboard rises over the choices; Escape still closes it.
        function test_opened_again_its_field_has_let_the_focus_go() {
            const chooser = createTemporaryObject(chooserComponent, root)
            const hour = child(chooser.column, "afterHour")
            for (let time = 0; time < 2; ++time) {
                chooser.ask("zz-shop")
                tryVerify(() => chooser.opened)
                wait(20)
                verify(!hour.activeFocus, "time " + time)
                hour.forceActiveFocus()
                verify(hour.activeFocus)
                chooser.close()
                tryVerify(() => !chooser.visible)
            }
            chooser.ask("zz-shop")
            tryVerify(() => chooser.opened)
            keyClick(Qt.Key_Escape)
            tryVerify(() => !chooser.opened)
        }
    }
}
