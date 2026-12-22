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

    Component {
        id: bookmarksComponent

        App.BookmarksPage {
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

        function test_bookmarks() {
            const page = createTemporaryObject(bookmarksComponent, root)
            page.shown = { store: "open", problem: "", folders: [], categories: ["Home", "Work"], bookmarks: [
                { title: "Bank", address: "https://bank.example", file: "", note: "", folder: "", categories: ["Home"], made: "2026-01-02T10:00:00+01:00", changed: "2026-03-01T10:00:00+01:00" },
                { title: "Atlas", address: "https://atlas.example", file: "", note: "", folder: "", categories: ["Work"], made: "2026-02-02T10:00:00+01:00", changed: "" }
            ] }
            waitForRendering(page)
            const head = checkHead(page, "bookmarksHead", ["ui-bookmarks", "bookmarks-add"])
            compare(page.rows.map(b => b.title), ["Atlas", "Bank"], "by name")
            const sort = named(head, "sort").parent
            sort.picked("made")
            compare(page.rows.map(b => b.title), ["Atlas", "Bank"], "the newest made first")
            sort.picked("changed")
            compare(page.rows.map(b => b.title), ["Bank", "Atlas"], "one never changed comes last")
            const category = named(head, "filter:category")
            compare(category.iconName, "tag")
            verify(!category.chosen, "every category: at rest")
            category.parent.picked(["Work"])
            compare(page.rows.map(b => b.title), ["Atlas"])
            verify(category.chosen)
            head.showAll()
            compare(page.rows.length, 2)
            verify(named(head, "viewMore").visible, "Exporter… in ⋮")
            // A 1-point border between the folders and the list, which drags; a thin neutral scroll bar.
            const edge = named(page, "treeEdge")
            verify(edge !== null && edge.visible && edge.lined)
            const border = named(edge, "columnBorder")
            verify(border.visible)
            compare(border.width, 1)
            verify(Qt.colorEqual(border.color, look.line))
            compare(edge.keyBase, "pane-width.bookmarks.tree")
            const tree = named(page, "bookmarkFolders")
            const bar = all(tree, i => i.objectName === "treeScrollBar")[0]
            verify(bar !== undefined, "the tree's own scroll bar")
            const handle = named(bar, "treeScrollHandle")
            verify(handle.implicitWidth === 3 && !Qt.colorEqual(handle.color, look.accent), "3 points, never the accent")
            verify(!named(edge, "cardEdgeGrip").visible, "no grip at rest")
        }

        function test_papers() {
            const page = createTemporaryObject(papersComponent, root, { shown: { store: true, problem: "", kinds: [], families: [{ label: "Identity", papers: [{ id: "a", title: "Passport", holder: "Sam", persons: ["p1"] }, { id: "b", title: "Card", holder: "Alex", persons: ["p2"] }] }], choices: [], chips: [{ id: "p1", name: "Sam" }, { id: "p2", name: "Alex" }] } })
            waitForRendering(page)
            const head = checkHead(page, "papersHead", ["ui-papers", "papers-add", "papers-help"])
            const person = named(page, "filter:person")
            verify(person.visible)
            compare(person.iconName, "user-identity")
            verify(named(page, "papersFor").multi, "persons ticked together, boxes (R5-4)")
            named(page, "papersFor").picked(["p1"])
            compare(page.forIds, ["p1"])
            verify(person.chosen, "set: the selected look")
            verify(named(head, "viewShowAll").visible)
            named(page, "papersFor").picked(["p1", "p2"])
            compare(page.forIds, [], "every one ticked: everyone's, no filter")
            // « Tout » unticked: everyone's shown, every box empty, never ticked again (R6-7).
            named(page, "papersFor").picked([])
            compare(page.forIds, [])
            compare(named(page, "papersFor").chosen.length, 0, "nothing ticked again")
            named(page, "papersFor").picked(["p2"])
            head.showAll()
            compare(page.forIds, [])
            compare(named(page, "papersFor").chosen.length, 2, "« Tout afficher »: every one ticked again")
            page.query = "pass"
            verify(page.matches({ title: "Passport" }) && !page.matches({ title: "Card" }))
        }
    }
}
