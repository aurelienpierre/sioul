// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « How was it? » (HowWasIt.qml): the task read, and what it felt written, off the
// window's thread. A second tile tapped before the first is written keeps the first; what
// could not be written is taken back and said.

import QtQuick
import QtTest
import "../../qml"

Item {
    width: 700
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property var asked: []
        signal actedOff(string token, string answer)

        function actOff(token, act, json) {
            mock.asked = mock.asked.concat([{ token: token, act: act, json: JSON.parse(json) }])
        }
        function text(key) {
            return key
        }
        function textArgs(key, args) {
            return key
        }
        function textWith(key, name, value) {
            return key
        }
    }

    HowWasIt {
        id: popup

        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "HowWasIt"
        when: windowShown

        readonly property var one: ({ cognitive: 2, emotional: null, anxiety: null, body: null, gain: null })
        readonly property var two: ({ cognitive: 2, emotional: 3, anxiety: null, body: null, gain: null })

        function init() {
            popup.close()
            mock.asked = []
            mock.status = ""
        }
        function answer(at, given) {
            mock.actedOff(mock.asked[at].token, JSON.stringify(given))
        }

        function test_the_last_task_asked_for_alone_opens_it() {
            popup.ask("a")
            popup.ask("b")
            answer(0, { uid: "a", card: { title: "First" }, edit: { title: "First" } })
            verify(!popup.visible, "an older one's answer let go")
            answer(1, { uid: "b", card: { title: "Second" }, edit: { title: "Second" } })
            tryVerify(() => popup.visible)
            compare([popup.uid, popup.title], ["b", "Second"])
        }

        function test_a_second_tile_keeps_the_first() {
            popup.ask("a")
            answer(0, { card: { title: "First" }, edit: { title: "First" } })
            popup.keep(one)
            compare(popup.kept, one, "shown at once")
            popup.keep(two)
            compare(mock.asked.slice(1).map(a => [a.act, a.json.uid, a.json.felt]), [["felt", "a", one], ["felt", "a", two]])
            answer(1, { problem: "" })
            compare(popup.kept, two)
            answer(2, { problem: "Not written." })
            compare(popup.kept, one, "taken back")
        }

        function test_what_failed_once_it_is_open_on_another_is_said() {
            popup.ask("a")
            answer(0, { card: { title: "First" }, edit: { title: "First" } })
            popup.keep(one)
            popup.ask("b")
            answer(2, { card: { title: "Second" }, edit: { title: "Second" } })
            answer(1, { problem: "Not written." })
            compare(mock.status, "Not written.")
            compare(popup.kept, null, "the other task's stays as it is")
        }
    }
}
