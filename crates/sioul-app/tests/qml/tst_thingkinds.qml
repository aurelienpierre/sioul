// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Add" and "Link to…" on every card (AddMenu.qml, LinkPicker.qml): both
// built from the one list of the kinds Sioul ties (`sioul.thingKinds`,
// `links::object_kinds`). Link to offers every kind, from a message, a note
// and a task alike; Add offers the kinds the window makes from that thing,
// and a message's Add no message (Reply does that). A kind the list gains
// later ("garden", made up here) is offered to link with no change to any
// card, and stays out of Add, which cannot make it. Link to's kinds are one
// list on phones and computers alike: beside the results on a computer,
// above them on a phone, where it scrolls and each row is a fingertip tall.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 800
    height: 700

    Theme {
        id: testTheme
    }

    // Made up: the kinds as the backend lists them, a new one at the end.
    QtObject {
        id: mock

        property var kinds: ["task", "event", "mail", "draft", "note", "contact", "person", "budget", "project", "paper", "contract", "letter", "invoice", "movement", "client", "site", "call", "bookmark", "supply", "text"]
        property var made: []

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function thingKinds() {
            return JSON.stringify(mock.kinds)
        }
        // What the tie index names besides the reading (made up): a bookmark, a supply, a text.
        readonly property var named: [
            { uri: "sioul:bookmark/aidrulesbookmark", kind: "bookmark", title: "Housing aid rules", detail: "aid.example.org", when: "", key: "", linked: false },
            { uri: "sioul:supply/stamps", kind: "supply", title: "Green stamps", detail: "Post", when: "", key: "", linked: false },
            { uri: "sioul:text/0123456789abcdef0123456789abcdef", kind: "text", title: "Noa Linden", detail: "The parcel waits at the shop", when: "Monday", key: "", linked: false }
        ]
        function searchThings(query, kind, from) {
            return JSON.stringify(query === "" ? [] : mock.named.filter(r => kind === "" || r.kind === kind))
        }
    }

    // The window's side: what Add asks of it.
    QtObject {
        id: windowStandIn

        function addLinked(kind, source) {
            mock.made = mock.made.concat([kind])
        }
    }

    Component {
        id: pickerComponent

        LinkPicker {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: menuComponent

        AddMenu {
            sioul: mock
            window: windowStandIn
            kindIcons: testTheme.kindIcons
        }
    }

    TestCase {
        name: "ThingKinds"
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

        // The kinds' list of an open picker, and the kinds it offers ("all" for "").
        function kindList(picker) {
            const found = all(picker.contentItem, i => i.objectName === "linkKinds")
            verify(found.length === 1, "one list of kinds")
            return found[0]
        }
        function chips(picker) {
            const model = kindList(picker).model
            const out = []
            for (let i = 0; i < model.length; ++i)
                out.push(model[i] === "" ? "all" : model[i])
            return out
        }
        // One kind's row, made where the list scrolls to it.
        function kindRow(picker, kind) {
            const list = kindList(picker)
            list.positionViewAtIndex(picker.kinds.indexOf(kind === "all" ? "" : kind), ListView.Contain)
            let row = null
            tryVerify(() => {
                row = all(list.contentItem, i => i.objectName === "linkKind:" + kind)[0] || null
                return row !== null
            })
            return row
        }

        function source(kind) {
            return { uri: "sioul:" + kind + "/x", kind: kind, key: "x", title: "A thing", address: kind === "mail" ? "someone@example.org" : "", known: false }
        }

        function cleanup() {
            mock.kinds = ["task", "event", "mail", "draft", "note", "contact", "person", "budget", "project", "paper", "contract", "letter", "invoice", "movement", "client", "site", "call", "bookmark", "supply", "text"]
            mock.made = []
            testTheme.touch = false
        }

        function test_link_to_offers_every_kind_from_every_card() {
            for (const from of ["mail", "note", "task"]) {
                const picker = createTemporaryObject(pickerComponent, root)
                picker.show(source(from), "")
                tryCompare(picker, "opened", true)
                const shown = chips(picker)
                compare(shown, ["all"].concat(mock.kinds), "from a " + from + ": all, then every kind")
                picker.close()
            }
        }

        // A computer: the kinds in a column beside the results, every kind a row, a click looks among it.
        function test_kinds_are_a_list_beside_the_results_on_a_computer() {
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("mail"), "")
            tryCompare(picker, "opened", true)
            verify(picker.wide, "a computer's dialog is wide")
            const list = kindList(picker)
            compare(list.count, mock.kinds.length + 1)
            tryVerify(() => list.height > 0 && list.width > 0 && list.width < picker.contentItem.width / 2, 5000, "a column beside the results")
            const row = kindRow(picker, "paper")
            verify(row.height >= 32)
            mouseClick(row)
            compare(picker.kind, "paper")
            verify(row.highlighted, "the kind chosen stands out")
            verify(all(picker.contentItem, i => i instanceof Button && String(i.text).indexOf("link-kind-") === 0).length === 0, "no chips")
            picker.close()
        }

        // A phone: the same list above the results, a few rows high, scrolling; each row a fingertip tall.
        function test_kinds_are_a_list_that_scrolls_on_a_phone() {
            testTheme.touch = true
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("note"), "")
            tryCompare(picker, "opened", true)
            picker.width = 380
            tryVerify(() => !picker.wide, 5000, "a phone's dialog is narrow")
            const list = kindList(picker)
            compare(list.count, mock.kinds.length + 1)
            tryVerify(() => Math.abs(list.width - picker.contentItem.width) < 1, 5000, "as wide as the dialog, above the results")
            verify(list.height <= 44 * 3.5 + 1, "a few rows high: " + list.height)
            verify(list.contentHeight > list.height, "it scrolls to every kind")
            const row = kindRow(picker, "text")
            verify(row.height >= 44, "a fingertip tall: " + row.height)
            mouseClick(row)
            compare(picker.kind, "text")
            picker.close()
        }

        // Bookmarks, supplies and texts come in the results, each by its kind, all together or alone.
        function test_bookmarks_supplies_and_texts_are_found() {
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("task"), "")
            tryCompare(picker, "opened", true)
            picker.type("aid")
            compare(picker.found.map(r => r.kind), ["bookmark", "supply", "text"])
            for (const kind of ["bookmark", "supply", "text"]) {
                mouseClick(kindRow(picker, kind))
                compare(picker.found.length, 1, kind)
                compare(picker.found[0].kind, kind)
                tryVerify(() => all(picker.contentItem, i => i instanceof ItemDelegate && i.Accessible.name === picker.found[0].title).length === 1, 5000, "its row: " + kind)
            }
            picker.close()
        }

        function test_add_offers_what_the_window_makes() {
            const fromMail = createTemporaryObject(menuComponent, root, { source: source("mail") })
            compare(fromMail.offered, ["task", "event", "note", "contact"], "a message's Add: no message, Reply does that")
            const fromNote = createTemporaryObject(menuComponent, root, { source: source("note") })
            compare(fromNote.offered, ["task", "event", "mail"])
            const fromTask = createTemporaryObject(menuComponent, root, { source: source("task") })
            compare(fromTask.offered, ["event", "mail", "note"])
            // Each entry is a menu's item, named by its kind, and asks the window for it.
            tryVerify(() => fromMail.count === 4)
            fromMail.itemAt(0).triggered()
            compare(mock.made, ["task"])
        }

        // A kind the list gains later: offered to link with no change to a card; never in Add.
        function test_a_new_kind_comes_without_a_change_to_the_cards() {
            mock.kinds = mock.kinds.concat(["garden"])
            const picker = createTemporaryObject(pickerComponent, root)
            picker.show(source("note"), "")
            tryCompare(picker, "opened", true)
            verify(chips(picker).indexOf("garden") >= 0, "the new kind in Link to")
            picker.close()
            const menu = createTemporaryObject(menuComponent, root, { source: source("note") })
            verify(menu.offered.indexOf("garden") < 0, "never in Add, which cannot make it")
        }
    }
}
