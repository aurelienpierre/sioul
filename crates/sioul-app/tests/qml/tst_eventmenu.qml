// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An appointment's menu (EventMenu.qml) reads its event off the window's
// thread (`ask("event-menu")`, I/O audit #9): asked once with the row's file
// and time, nothing opened before the answer, then opened with what the file
// allows; an answer for another row is not taken; an event gone opens
// nothing; the old synchronous door is never called. Made up. Run by
// tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 600

    QtObject {
        id: mock

        signal answered(string key, string answer)
        property var asks: []
        property int doors: 0
        function ask(kind, json) {
            mock.asks = mock.asks.concat([kind + " " + json])
            return ""
        }
        function eventCard(key, start) {
            mock.doors += 1
            return "{}"
        }
        function text(key) {
            return key
        }
    }

    QtObject {
        id: fakeWindow

        function linkFrom(source) {
        }
    }

    QtObject {
        id: fakeHost

        property var eventCard: null
        function show(ref) {
        }
    }

    EventMenu {
        id: menu

        sioul: mock
        window: fakeWindow
        host: fakeHost
    }

    TestCase {
        name: "EventMenu"
        when: windowShown

        function test_the_menu_reads_its_event_off_the_window_s_thread() {
            mock.asks = []
            menu.ask({ srcKey: "/c/dentist.ics", srcStart: 4000000000 })
            const args = JSON.stringify({ key: "/c/dentist.ics", start: 4000000000 })
            compare(mock.asks, ["event-menu " + args], "asked once, by its file and its time")
            verify(!menu.opened && menu.event === null, "nothing before its answer")
            mock.answered("event-menu " + JSON.stringify({ key: "/c/other.ics", start: 0 }), JSON.stringify({ key: "/c/other.ics", uid: "o", summary: "Other", start: 0, read_only: false, with_others: false, task: "" }))
            verify(!menu.opened && menu.event === null, "another row's answer")
            mock.answered("event-menu " + args, JSON.stringify({ key: "/c/dentist.ics", uid: "d", summary: "Dentist", start: 4000000000, read_only: false, with_others: false, task: "" }))
            tryVerify(() => menu.opened, 2000, "opened on its answer")
            compare(menu.event.summary, "Dentist")
            menu.close()
            // An event gone since: nothing opens.
            menu.ask({ srcKey: "/c/gone.ics", srcStart: 0 })
            mock.answered("event-menu " + JSON.stringify({ key: "/c/gone.ics", start: 0 }), "{}")
            wait(50)
            verify(!menu.opened && menu.event === null, "gone: no menu")
            compare(mock.doors, 0, "the old door never called")
        }
    }
}
