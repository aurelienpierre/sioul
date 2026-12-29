// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The places (Places.qml) on a phone held sideways, a window of 800 × 360
// with a finger's rows: the place shown is seen whole, never half under New,
// and the list keeps room for three places at least, closing the work day
// and the day going to the end of the scrolled places; their long French
// names on two lines, never cut. A tall column keeps them in its foot, on one
// line in a pointer's row. On a stand-in for Sioul; run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 800
    height: 360

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property bool busy: false
        property string synced: ""
        property bool telephony: true
        property string deviceKind: "phone"

        // The two long names as the French words say them; every other word its key.
        function text(key) {
            return ({ "review-close-work": "Travail fini pour aujourd’hui", "review-close-night": "Journée finie, avant de dormir" })[key] || key
        }
        function syncNow() {
        }
    }

    QtObject {
        id: fakeWindow

        property bool compact: false
        property bool ownTitleBar: false
        property int page: 10
        property bool placesOpen: false

        function sayRailTip(item, shown, ms) {
        }
        function showNewMenu() {
        }
        function togglePlaces(named) {
        }
        function reviewDay(kind) {
        }
    }

    Component {
        id: placesComponent

        Places {
            width: 216
            height: root.height
            window: fakeWindow
            theme: testTheme
            sioul: mock
            named: true
        }
    }

    TestCase {
        name: "PlacesLandscape"
        when: windowShown

        function cleanup() {
            testTheme.touch = false
            fakeWindow.page = 10
        }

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

        // Each closing button's name, as its label draws it: the Text that says it.
        function label(places, words) {
            return all(places, i => i.text === words && i.lineCount !== undefined && i.visible)[0]
        }

        // Her report of 28 December 2026: on the phone held sideways, on Health's page, the
        // place shown was half hidden under « Nouveau », and the two closings cut with « … ».
        function test_a_phone_held_sideways_shows_the_place_whole() {
            testTheme.touch = true
            fakeWindow.page = 10
            const places = createTemporaryObject(placesComponent, root)
            waitForRendering(places)
            compare(places.row, 44, "a finger's row")
            verify(places.cramped, "too short for three places above a foot that closes the day too")
            const list = places.list
            verify(list.y >= places.addButton.y + places.addButton.height, "the places start under New")
            verify(list.height >= 3 * places.row, "room for three places: " + list.height)
            const shown = places.repeater.itemAt(1)
            compare(shown.name, "ui-health")
            verify(shown.current)
            tryVerify(() => shown.y >= list.contentY - 0.5 && shown.y + shown.height <= list.contentY + list.height + 0.5, 2000, "the place shown whole in view")
            // Closing the day ends the places, out of the foot.
            verify(!findChild(places, "closingInFoot").visible, "not in the foot")
            const inList = findChild(places, "closingInList")
            verify(inList.visible && inList.height >= 2 * places.row, "at the end of the places")
            // Their names on two lines, never cut.
            for (const words of ["Travail fini pour aujourd’hui", "Journée finie, avant de dormir"]) {
                const text = label(places, words)
                verify(text !== undefined, words)
                verify(!text.truncated, words + " is cut")
                verify(text.lineCount <= 2, words + ": " + text.lineCount + " lines")
                verify(text.height <= places.row, words + " stays in its row")
            }
            // The last place, Supplies, still reached by scrolling: the list keeps its places.
            fakeWindow.page = 17
            const last = places.repeater.itemAt(places.repeater.count - 1)
            tryVerify(() => last.y >= list.contentY - 0.5 && last.y + last.height <= list.contentY + list.height + 0.5, 2000, "Supplies in view")
        }

        // A tall column (a computer's window, a pointer's rows): closing the day stays in the
        // foot, its names on one line as before.
        function test_a_tall_column_keeps_closing_the_day_in_its_foot() {
            const places = createTemporaryObject(placesComponent, root, { height: 760 })
            waitForRendering(places)
            compare(places.row, 36)
            verify(!places.cramped)
            verify(findChild(places, "closingInFoot").visible, "in the foot")
            verify(!findChild(places, "closingInList").visible, "not among the places")
            const text = label(places, "Travail fini pour aujourd’hui")
            verify(text !== undefined)
            compare(text.maximumLineCount, 1, "one line in a pointer's row")
        }
    }
}
