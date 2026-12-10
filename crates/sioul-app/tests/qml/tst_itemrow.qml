// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One row of a list of days (ItemRow.qml: What comes, a phone's Month): an
// event's categories follow its line, each with its look (TagChip.qml,
// docs/looks.md), quiet and without an edge; a row with none makes nothing
// for them. At a phone's width and a computer's. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1280
    height: 400

    Theme {
        id: testTheme
    }

    Component {
        id: rowComponent

        ItemRow {
            theme: testTheme
            when: "09:00 – 10:00"
            title: "Dentist"
            kind: "event"
        }
    }

    TestCase {
        name: "ItemRow"
        when: windowShown

        function all(item, test, out) {
            out = out || []
            if (item === null || item === undefined)
                return out
            if (test(item))
                out.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], test, out)
            if (item.contentItem && item.contentItem !== item && kids.indexOf(item.contentItem) < 0)
                all(item.contentItem, test, out)
            return out
        }

        function cleanup() {
            testTheme.tagLooks = ({})
        }

        function test_an_event_s_categories_follow_its_line() {
            testTheme.tagLooks = { category: { health: { icon: "love", colour: "", coloured: false } } }
            for (const width of [412, 1280]) {
                const row = createTemporaryObject(rowComponent, root, { width: width, compact: width < 600, tags: ["Health", "Errands"] })
                tryVerify(() => all(row, c => c.objectName === "tagChip").length === 2, 5000, "two chips at " + width)
                const shown = all(row, c => c.objectName === "tagChip")
                compare(shown.map(c => c.name), ["Health", "Errands"])
                compare(shown[0].iconName, "love", "its look's icon")
                verify(!shown[0].framed && shown[0].quiet, "quiet, without an edge, within a row")
                verify(shown[1].mapToItem(row, 0, 0).x + shown[1].width <= row.width + 1, "within the row at " + width)
                verify(String(row.Accessible.name).indexOf("#Health") >= 0, "said to a screen reader")
            }
        }

        function test_a_row_without_tags_makes_nothing_for_them() {
            const row = createTemporaryObject(rowComponent, root, { width: 412 })
            const loader = all(row, c => c.objectName === "itemRowTags")[0]
            verify(loader !== undefined)
            verify(!loader.active && loader.item === null)
        }
    }
}
