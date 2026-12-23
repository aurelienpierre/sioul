// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Trouver un moment… » (FindTime.qml; shared availability §5) on a stand-in
// for Sioul: the search asked off the window's thread with the people ticked
// and the event's length; three times, each with whom it rests on; a time
// chosen given back and nothing saved; none: one sentence and « Élargir »,
// which searches the wider window; a person unticked searched again. At a
// phone's width the card fits. Invented people.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 412
    height: 800

    App.Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal answered(string key, string answer)

        property var asked: []
        property string answer: ""

        function text(key) { return key }
        function ask(kind, json) {
            mock.asked = mock.asked.concat([JSON.parse(json)])
            return mock.answer
        }
    }

    readonly property string three: JSON.stringify({ people: [], kept: false, none: "", wider: null, times: [
        { start: 1800000000, end: 1800003600, sure: true, in_work_hours: false, said: "vous et Sam" },
        { start: 1800010000, end: 1800013600, sure: false, in_work_hours: false, said: "vous · Lou non lu" },
        { start: 1800020000, end: 1800023600, sure: true, in_work_hours: true, said: "vous et Sam · pendant le travail" }
    ] })

    Component {
        id: finderComponent

        App.FindTime {
            sioul: mock
            theme: testTheme
        }
    }

    function named(item, name, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            const child = item.children[i]
            if (child.objectName === name)
                out.push(child)
            root.named(child, name, out)
        }
        return out
    }

    TestCase {
        name: "FindTime"
        when: windowShown

        function init() {
            mock.asked = []
            mock.answer = root.three
        }

        function test_three_times_say_whom_they_rest_on_and_one_is_chosen() {
            const finder = createTemporaryObject(finderComponent, root)
            finder.begin([{ id: "person:sam", name: "Sam", colour: "#0072b2", on: true }, { id: "card:lou", name: "Lou", colour: "#e69f00", on: false }], 45, "zz-uid")
            tryVerify(() => finder.opened)
            waitForRendering(finder.contentItem)
            wait(100)
            compare(mock.asked[0], { with: ["person:sam"], minutes: 45, from: 0, to: 0, ignore: "zz-uid", work: false }, "the people ticked, the event's length, never itself")
            const lines = [0, 1, 2].map(i => root.named(finder.contentItem, "findTime:" + i)[0])
            verify(lines.every(l => l && l.visible))
            verify(lines[1].text.endsWith("vous · Lou non lu") && lines[2].text.indexOf("pendant le travail") > 0)
            verify(finder.width <= root.width, "fits a phone")
            let chosen = null
            finder.picked.connect((start, end) => chosen = [start, end])
            mouseClick(lines[0])
            compare(chosen, [1800000000, 1800003600], "given back; nothing saved here")
            verify(!finder.opened)
        }

        // Review 29 R29-16: a time's day and hours as the backend says them, in Sioul's zone.
        function test_a_time_is_said_in_sioul_s_zone() {
            const finder = createTemporaryObject(finderComponent, root)
            compare(finder.line({ start: 0, end: 3600, said: "vous et Sam", when: "jeu. 17  14:00–15:00" }), "jeu. 17  14:00–15:00  ·  vous et Sam")
        }

        // Review 29 R29-9: the fewest-busy times shown, « Élargir » stays in sight.
        function test_wider_stays_with_the_fallback() {
            mock.answer = JSON.stringify({ people: [], kept: false, none: "", wider: { from: 100, to: 400 }, times: [{ start: 1800000000, end: 1800003600, sure: true, in_work_hours: false, said: "vous · Sam ne peut pas" }] })
            const finder = createTemporaryObject(finderComponent, root)
            finder.begin([{ id: "person:sam", name: "Sam", on: true }], 60, "")
            tryVerify(() => finder.opened)
            waitForRendering(finder.contentItem)
            verify(root.named(finder.contentItem, "findTime:0")[0].visible)
            verify(root.named(finder.contentItem, "findTimeWider")[0].visible, "a wider window offered beside the fallback")
            finder.close()
        }

        // Review 29 R29-7: a work thing is asked as one, searched inside work hours first.
        function test_a_work_thing_is_asked_as_one() {
            const finder = createTemporaryObject(finderComponent, root)
            finder.begin([{ id: "person:sam", name: "Sam", on: true }], 30, "", true)
            tryVerify(() => finder.opened)
            compare(mock.asked[0].work, true)
            finder.close()
        }

        function test_a_person_unticked_searches_again() {
            const finder = createTemporaryObject(finderComponent, root)
            finder.begin([{ id: "person:sam", name: "Sam", on: true }], 60, "")
            tryVerify(() => finder.opened)
            waitForRendering(finder.contentItem)
            wait(100)
            const sam = root.named(finder.contentItem, "findWith:person:sam")[0]
            verify(sam.checked)
            mouseClick(sam)
            compare(mock.asked[mock.asked.length - 1].with, [])
            finder.close()
        }

        function test_none_says_so_and_widens() {
            mock.answer = JSON.stringify({ people: [], kept: false, times: [], none: "together-none", wider: { from: 100, to: 400 } })
            const finder = createTemporaryObject(finderComponent, root)
            finder.begin([], 30, "")
            tryVerify(() => finder.opened)
            waitForRendering(finder.contentItem)
            wait(100)
            const none = root.named(finder.contentItem, "findTimeNone")[0]
            verify(none.visible && none.text === "together-none")
            const wider = root.named(finder.contentItem, "findTimeWider")[0]
            verify(wider.visible)
            mouseClick(wider)
            const last = mock.asked[mock.asked.length - 1]
            compare([last.from, last.to], [100, 400])
            finder.close()
        }
    }
}
