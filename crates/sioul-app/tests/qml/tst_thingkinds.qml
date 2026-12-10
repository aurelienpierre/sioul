// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Add" and "Link to…" on every card (AddMenu.qml, LinkPicker.qml): both
// built from the one list of the kinds Sioul ties (`sioul.thingKinds`,
// `links::object_kinds`). Link to offers every kind, from a message, a note
// and a task alike; Add offers the kinds the window makes from that thing,
// and a message's Add no message (Reply does that). A kind the list gains
// later ("garden", made up here) is offered to link with no change to any
// card, and stays out of Add, which cannot make it. Run by tools/qml-test.sh.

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
        function searchThings(query, kind, from) {
            return "[]"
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

        // The kinds' chips of an open picker, by their words.
        function chips(picker) {
            return all(picker.contentItem, i => i instanceof Button && String(i.text).indexOf("link-kind-") === 0).map(b => String(b.text).slice("link-kind-".length))
        }

        function source(kind) {
            return { uri: "sioul:" + kind + "/x", kind: kind, key: "x", title: "A thing", address: kind === "mail" ? "someone@example.org" : "", known: false }
        }

        function cleanup() {
            mock.kinds = ["task", "event", "mail", "draft", "note", "contact", "person", "budget", "project", "paper", "contract", "letter", "invoice", "movement", "client", "site", "call", "bookmark", "supply", "text"]
            mock.made = []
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
