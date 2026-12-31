// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Bookmarks page (BookmarksPage.qml) on a phone (qml-test: android), at
// 412 by 860 points: the folders folded above the list behind one button,
// which say where you are and fold again once one is chosen; no new folder,
// no file read in nor list written out; a web bookmark opened in the phone's
// browser (android/BookmarkView.qml), the list still shown; with none, the
// line that says how the computers' come. On a stand-in for Sioul, its
// words as their keys. Run by tools/qml-test.sh, which makes the phone's
// set of files for it.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 860

    readonly property bool compact: true

    // The window's side card, as the page opens it (`openCard`): the references asked.
    property var cards: []
    function openCard(ref) {
        root.cards = root.cards.concat([ref])
    }

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal bookmarksAnswered(int ticket, string answer)

        property int tickets: 0
        property string store: "open"
        property var marks: mock.bookmarks
        // Made up: no real site, no real person.
        property var folders: ["Garden", "Recipes", "Recipes/Bread"]
        readonly property var bookmarks: [
            { id: "b1", title: "Sourdough starter", address: "https://example.org/starter", file: "", folder: "Recipes/Bread", categories: [], note: "", place: "example.org", line: "" },
            { id: "b2", title: "Rye loaf", address: "https://example.org/rye", file: "", folder: "Recipes/Bread", categories: [], note: "", place: "example.org", line: "" },
            { id: "b3", title: "Lentil soup", address: "https://example.org/soup", file: "", folder: "Recipes", categories: [], note: "", place: "example.org", line: "" },
            { id: "b4", title: "Pruning roses", address: "https://example.net/roses", file: "", folder: "Garden", categories: [], note: "", place: "example.net", line: "" },
            { id: "b5", title: "Train times", address: "https://example.com/trains", file: "", folder: "", categories: [], note: "", place: "example.com", line: "" }
        ]
        property var texts: ({})

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        function viewText(name) {
            return mock.texts[name] || ""
        }
        function setViewText(name, value) {
            const next = Object.assign({}, mock.texts)
            if (value === "")
                delete next[name]
            else
                next[name] = value
            mock.texts = next
        }
        // A call to Rust, answered after it returns its ticket, as the bookmarks' thread does.
        property var calls: []
        function bookmarksCall(action, args) {
            mock.calls = mock.calls.concat([action + " " + args])
            mock.tickets += 1
            const ticket = mock.tickets
            const answer = action === "page"
                ? JSON.stringify(mock.store === "open"
                    ? { store: "open", problem: "", folders: mock.folders, bookmarks: mock.marks, categories: [], unread: 0 }
                    : { store: "wait", problem: "", folders: [], bookmarks: [], categories: [], unread: 0 })
                : ""
            Qt.callLater(() => mock.bookmarksAnswered(ticket, answer))
            return ticket
        }
    }

    Loader {
        id: holder

        anchors.fill: parent
        sourceComponent: BookmarksPage {
            sioul: mock
            theme: testTheme
            window: root
            onPhone: true
        }
    }

    TestCase {
        name: "BookmarksPhone"
        when: windowShown

        readonly property var page: holder.item

        function init() {
            mock.texts = { "tree-open.bookmarks-folder": JSON.stringify(["Recipes"]) }
            mock.marks = mock.bookmarks
            holder.active = false
            holder.active = true
            tryVerify(() => page !== null && page.shown.store === "open")
            waitForRendering(page)
        }

        function test_the_folders_fold_above_the_list() {
            const tree = findChild(page, "bookmarkFolders")
            const list = findChild(page, "bookmarkList")
            verify(tree.folds && !tree.makes)
            verify(!findChild(page, "treeEdge").visible)
            compare(list.count, 5)
            const least = list.height
            verify(least > 600, "folded, the list takes the page: " + least)
            verify(tree.mapToItem(page, 0, tree.height).y <= list.mapToItem(page, 0, 0).y)
            tree.unfolded = true
            waitForRendering(page)
            tryVerify(() => list.height < least)
            verify(list.height >= 300, "unfolded, half the page at most: " + list.height)
            const line = findChild(page, "folderNode:Garden")
            tryVerify(() => line !== null && line.width > 0)
            mouseClick(line)
            compare(page.folder, "Garden")
            compare(page.rows.map(b => b.title).join(), "Pruning roses")
            verify(!tree.unfolded, "folded again")
        }

        function test_nothing_read_in_nor_written_out() {
            compare(findChild(page, "bookmarksHead").moreActions.length, 0)
        }

        function test_a_bookmark_s_page_goes_to_the_browser_and_the_list_stays() {
            const view = Qt.createComponent(Qt.resolvedUrl("../../qml/android/BookmarkView.qml")).createObject(root, { sioul: mock, theme: testTheme, window: root })
            verify(view !== null)
            const asked = []
            let closed = 0
            view.openExternally = url => asked.push(String(url))
            view.closeAsked.connect(() => closed += 1)
            view.show(mock.bookmarks[0], true)
            compare(asked.join(), "https://example.org/starter")
            compare(closed, 1)
            view.leave()
            view.destroy()
            // An address the web has not: nothing opens, the page stays its list.
            page.openView("none", false)
            compare(page.viewing, null)
        }

        function test_with_none_how_the_computers_come() {
            const line = findChild(page, "bookmarksPhoneEmpty")
            verify(!line.visible)
            mock.marks = []
            page.reload()
            tryVerify(() => line.visible)
            compare(line.text, "bookmarks-phone-empty")
            mock.store = "wait"
            page.reload()
            tryVerify(() => !line.visible)
            mock.store = "open"
        }
    }
}
