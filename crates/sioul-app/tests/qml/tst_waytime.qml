// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// How long a way takes you (WayTime.qml; docs/tasks.md, "Trips") on a
// stand-in for Sioul: the minutes the plan keeps shown first, yours once
// said; saved for its two places and how you go; the rough time taken again
// only once you said yours; a problem said, the form left open. Fiction
// only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var asked: []
        property var known: ({ own: null, planned: null })
        property string answer: ""

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function wayKnown(json) { return JSON.stringify(mock.known) }
        function sayWayTime(json) { mock.asked = mock.asked.concat([JSON.parse(json)]); return mock.answer }
    }

    Component {
        id: formComponent

        WayTime {
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "WayTime"
        when: windowShown

        function init() {
            mock.asked = []
            mock.known = { own: null, planned: null }
            mock.answer = ""
        }

        function opened() {
            const form = createTemporaryObject(formComponent, root)
            form.ask({ pair: "home | words:shop", minutes: 25, by: "bike" })
            tryCompare(form, "opened", true)
            waitForRendering(form.contentItem)
            return form
        }

        function test_your_time_is_said() {
            const form = opened()
            const minutes = findChild(form.contentItem, "wayTimeMinutes")
            compare(minutes.text, "25", "what the plan keeps")
            verify(!findChild(form.contentItem, "wayTimeBack").visible, "nothing of yours to take back")
            verify(!findChild(form.contentItem, "wayTimePlanned").visible)
            minutes.text = ""
            verify(!findChild(form.contentItem, "wayTimeKeep").enabled)
            minutes.text = "35"
            mouseClick(findChild(form.contentItem, "wayTimeKeep"))
            compare(mock.asked, [{ pair: "home | words:shop", by: "bike", minutes: 35 }])
            tryCompare(form, "visible", false)
        }

        // The wind of that day is said apart: what is offered to keep is the time with none.
        function test_the_wind_of_that_day_is_said_apart_data() {
            return [{ tag: "head", wind: 10, said: "travel-wind-that-day:travel-wind-head:10" }, { tag: "back", wind: -5, said: "travel-wind-that-day:travel-wind-back:5" }, { tag: "none", wind: undefined, said: "" }]
        }
        function test_the_wind_of_that_day_is_said_apart(data) {
            const form = createTemporaryObject(formComponent, root)
            form.ask({ pair: "home | words:shop", minutes: 25, wind: data.wind, by: "bike" })
            tryCompare(form, "opened", true)
            waitForRendering(form.contentItem)
            compare(findChild(form.contentItem, "wayTimeMinutes").text, "25")
            const line = findChild(form.contentItem, "wayTimeWind")
            compare(line.visible, data.said !== "")
            if (line.visible)
                compare(line.text, data.said)
        }

        function test_the_rough_time_comes_back() {
            mock.known = { own: 40, planned: 30 }
            const form = opened()
            compare(findChild(form.contentItem, "wayTimeMinutes").text, "40", "yours")
            compare(findChild(form.contentItem, "wayTimePlanned").text, "way-time-planned:30")
            mock.answer = "refused"
            mouseClick(findChild(form.contentItem, "wayTimeBack"))
            compare(mock.asked[0].minutes, null)
            verify(form.opened, "left open")
            compare(findChild(form.contentItem, "wayTimeProblem").text, "refused")
        }
    }
}
