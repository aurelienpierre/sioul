// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Each view's head, made on a stand-in that answers every call with nothing
// (a JavaScript Proxy: a page asks Sioul for much, the head needs little):
// the views' one head is there (ViewHead.qml), with no title row and no
// "new" button of the page's own (« Nouveau » makes everything), its
// drop-downs each with its icon and its name, in the paradigm's order.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 1400
    height: 900

    App.Theme {
        id: look
    }

    // Every call answers "" (or what `answers` holds), every word is its key.
    property var said: ({ text: key => key, textWith: (key, n, v) => key, textCounted: (key, n) => key, textArgs: (key, a) => key, viewDisplay: () => "{}" })
    property var stand: new Proxy({}, {
        get: (target, name) => {
            if (typeof name !== "string")
                return undefined
            if (root.said[name] !== undefined)
                return root.said[name]
            return () => ""
        }
    })

    QtObject {
        id: shell

        property bool compact: false
        property int page: 0

        function showNewMenu() {}
        function openCard() {}
    }

    Component {
        id: papersComponent

        App.PapersPage {
            width: root.width
            height: root.height
            sioul: root.stand
            theme: look
            window: shell
        }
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

    function named(item, name) {
        return all(item, i => i.objectName === name)[0] || null
    }

    TestCase {
        name: "ViewHeads"
        when: windowShown

        // No title row, no button of its own that makes something new.
        function checkHead(page, headName, gone) {
            const head = named(page, headName)
            verify(head !== null, headName)
            for (const words of gone)
                compare(all(page, i => i.visible && i.text === words).length, 0, "« " + words + " » is gone")
            verify(named(head, "viewHeadToolsLine").visible)
            return head
        }

        function test_papers() {
            const page = createTemporaryObject(papersComponent, root, { shown: { store: true, problem: "", kinds: [], families: [{ label: "Identity", papers: [{ id: "a", title: "Passport", holder: "Sam", persons: ["p1"] }, { id: "b", title: "Card", holder: "Alex", persons: ["p2"] }] }], choices: [], chips: [{ id: "p1", name: "Sam" }, { id: "p2", name: "Alex" }] } })
            waitForRendering(page)
            const head = checkHead(page, "papersHead", ["ui-papers", "papers-add", "papers-help"])
            const person = named(page, "filter:person")
            verify(person.visible)
            compare(person.iconName, "user-identity")
            named(page, "papersFor").picked(["p1"])
            compare(page.forId, "p1")
            verify(person.chosen, "set: the selected look")
            verify(named(head, "viewShowAll").visible)
            head.showAll()
            compare(page.forId, "")
            page.query = "pass"
            verify(page.matches({ title: "Passport" }) && !page.matches({ title: "Card" }))
        }
    }
}
