// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A page's scroll kept between starts (KeptScroll.qml; docs/android.md,
// "Starting"): given back once the content can hold it, never after the
// person moved first nor once the content showed a while; kept when the page
// is left, never at each movement. On a stand-in for Sioul's kept numbers.
// Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 400
    height: 600

    QtObject {
        id: mock

        property var numbers: ({})
        property int writes: 0

        function viewNumber(name) {
            return mock.numbers[name] || 0
        }
        function setViewNumber(name, value) {
            const next = Object.assign({}, mock.numbers)
            next[name] = value
            mock.numbers = next
            mock.writes += 1
        }
    }

    Component {
        id: pageComponent

        Item {
            id: page

            property alias list: rows
            property alias kept: keeper
            property int count: 0
            property bool writes: true

            anchors.fill: parent

            ListView {
                id: rows

                anchors.fill: parent
                model: page.count
                delegate: Rectangle {
                    required property int index

                    width: 400
                    height: 40
                }
            }
            KeptScroll {
                id: keeper

                sioul: mock
                key: "test"
                writes: page.writes
                view: rows
            }
        }
    }

    TestCase {
        name: "KeptScroll"
        when: windowShown

        function init() {
            mock.numbers = {}
            mock.writes = 0
        }

        function test_given_back_once_the_content_holds_it() {
            mock.numbers = { "scroll.test": 801 }
            const page = createTemporaryObject(pageComponent, root)
            compare(page.list.contentY - page.list.originY, 0, "no content yet: at the top")
            page.count = 200
            tryCompare(page.kept, "done", true)
            compare(Math.round(page.list.contentY - page.list.originY), 800, "where it was left")
            compare(mock.writes, 0, "nothing written by giving it back")
        }

        function test_kept_when_the_page_is_left_not_at_each_movement() {
            const page = createTemporaryObject(pageComponent, root)
            page.count = 200
            waitForRendering(page)
            page.list.contentY = page.list.originY + 400
            compare(mock.writes, 0)
            page.visible = false
            compare(mock.numbers["scroll.test"], 401, "kept as it was left")
        }

        function test_never_given_back_after_the_person_moved() {
            mock.numbers = { "scroll.test": 801 }
            const page = createTemporaryObject(pageComponent, root)
            page.count = 10
            waitForRendering(page)
            // The person flicks first, the content still short of the place.
            mouseDrag(page.list, 200, 300, 0, -100)
            page.count = 200
            wait(50)
            verify(page.kept.done)
            verify(Math.round(page.list.contentY - page.list.originY) < 800, "the list did not jump")
        }

        // A page taken down, its Sioul already undone (a log of 24 December 2026, KeptScroll.qml:62):
        // left, it keeps nothing and says no error.
        function test_a_page_taken_down_keeps_nothing_and_says_no_error() {
            failOnWarning(/TypeError/)
            const page = createTemporaryObject(pageComponent, root)
            page.count = 200
            waitForRendering(page)
            page.kept.sioul = null
            page.visible = false
            compare(mock.writes, 0, "nothing kept")
        }

        // In memory only (a page let go while Sioul runs, PageKeeper.qml): nothing read or
        // written; the place the page gave is handed back once the content holds it.
        function test_in_memory_the_place_comes_back_and_nothing_is_written() {
            mock.numbers = { "scroll.test": 801 }
            const page = createTemporaryObject(pageComponent, root, { writes: false })
            page.count = 200
            waitForRendering(page)
            compare(page.list.contentY - page.list.originY, 0, "the number kept between starts is not read")
            page.list.contentY = page.list.originY + 400
            compare(page.kept.place(), 401, "where it is")
            page.visible = false
            compare(mock.writes, 0, "nothing written as it is left")
            const again = createTemporaryObject(pageComponent, root, { writes: false })
            again.kept.restore(401)
            compare(again.list.contentY - again.list.originY, 0, "no content yet: at the top")
            again.count = 200
            tryCompare(again.kept, "done", true)
            compare(Math.round(again.list.contentY - again.list.originY), 400, "where it was")
            compare(mock.writes, 0)
            // The top: nothing to give back.
            const top = createTemporaryObject(pageComponent, root, { writes: false })
            top.kept.restore(1)
            top.count = 200
            wait(50)
            compare(top.list.contentY - top.list.originY, 0)
        }

        function test_never_given_back_once_the_content_showed_a_while() {
            mock.numbers = { "scroll.test": 801 }
            const page = createTemporaryObject(pageComponent, root)
            page.count = 10
            waitForRendering(page)
            wait(1700)
            page.count = 200
            wait(50)
            compare(Math.round(page.list.contentY - page.list.originY), 0, "a list read at its top for a while stays there")
        }
    }
}
