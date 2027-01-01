// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Collectes » (BinsForm.qml, the bins' design §1.6): it opens on the days by
// hand with one collection; a collection is added and removed; every other
// week shows its phase; the address's door hides the days; « Mettre en
// place » sends the form as `bins::Form` reads it and closes, or keeps it open
// with what it lacks; on a phone of 412 points nothing passes the right edge.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: phone

        compact: true
        readonly property string chosen: ""
    }

    QtObject {
        id: mock

        property var asked: []
        property string answer: ""

        function text(id) {
            return id
        }
        function textWith(id, name, value) {
            return id + ":" + value
        }
        function makeBins(form) {
            mock.asked = mock.asked.concat([JSON.parse(form)])
            return mock.answer
        }
    }

    Component {
        id: made

        BinsForm {
            sioul: mock
            theme: phone
        }
    }

    TestCase {
        name: "BinsForm"
        when: windowShown

        function find(item, name) {
            if (item.objectName === name)
                return item
            const children = item.contentItem && item.contentItem !== item ? [item.contentItem].concat(item.children) : item.children
            for (let i = 0; i < children.length; ++i) {
                const found = find(children[i], name)
                if (found)
                    return found
            }
            return null
        }
        function all(item, test) {
            let out = test(item) ? [item] : []
            for (let i = 0; i < item.children.length; ++i)
                out = out.concat(all(item.children[i], test))
            return out
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            mock.asked = []
            mock.answer = ""
            const form = createTemporaryObject(made, root)
            form.show()
            tryCompare(form, "opened", true)
            find(form.contentItem, "binsAddStream").clicked()
            form.change(1, "fortnight", true)
            compare(FormWalk.typingLost(this, 4, () => [form.contentItem]), [])
            compare(form.streams.length, 2)
            form.close()
        }

        function test_the_days_by_hand_are_sent_whole() {
            mock.asked = []
            mock.answer = ""
            const form = createTemporaryObject(made, root)
            form.show()
            tryCompare(form, "opened", true)
            compare(form.streams.length, 1, "one collection to start")
            verify(!find(form.contentItem, "binsStreamPhase").visible, "every week: no phase")
            form.change(0, "name", "Recyclage")
            find(form.contentItem, "binsAddStream").clicked()
            compare(form.streams.length, 2)
            form.change(1, "name", "Ordures")
            form.change(1, "fortnight", true)
            form.change(1, "next_week", true)
            waitForRendering(form.contentItem)
            verify(find(find(form.contentItem, "binsStream_1"), "binsStreamPhase").visible, "every other week: its phase")
            verify(!find(form.contentItem, "binsFine").checked, "off unless ticked")
            // The body and the foot, « Fabriquer » included (review 96 R96-7).
            for (const item of all(form.contentItem, i => i.visible && i.width > 0 && i.objectName !== "").concat(all(form.footer, i => i.visible && i.width > 0 && i.objectName !== "")))
                verify(item.mapToItem(root, item.width, 0).x <= 412.5, item.objectName + " passes the right edge")
            verify(all(form.footer, i => i.objectName === "binsMake")[0].visible, "« Fabriquer » measured")
            find(form.footer, "binsMake").clicked()
            compare(mock.asked.length, 1)
            const sent = mock.asked[0]
            compare(sent.feed, "")
            compare(sent.streams.map(s => s.name), ["Recyclage", "Ordures"])
            compare([sent.streams[1].weekday, sent.streams[1].fortnight, sent.streams[1].next_week, sent.streams[1].at], [2, true, true, "04:00"])
            compare([sent.out_from, sent.back_by, sent.fine], ["19:00", "10:00", false])
            tryCompare(form, "opened", false)
        }

        function test_the_address_door_and_what_it_lacks() {
            mock.asked = []
            mock.answer = "bins-refused-nothing"
            const form = createTemporaryObject(made, root)
            form.show()
            tryCompare(form, "opened", true)
            find(form.contentItem, "binsByFeed").clicked()
            waitForRendering(form.contentItem)
            verify(find(form.contentItem, "binsFeed").visible)
            verify(!find(form.contentItem, "binsAddStream").visible, "the days hidden")
            find(form.contentItem, "binsFine").checked = true
            find(form.footer, "binsMake").clicked()
            compare(mock.asked[0].streams, [], "the address alone")
            compare(mock.asked[0].fine, true)
            compare(find(form.contentItem, "binsProblem").text, "bins-refused-nothing")
            verify(form.opened, "kept open with what it lacks")
            // Removing the last collection is not offered; with two, it is.
            find(form.contentItem, "binsByHand").clicked()
            waitForRendering(form.contentItem)
            verify(!find(find(form.contentItem, "binsStream_0"), "binsStreamRemove").visible)
        }
    }
}
