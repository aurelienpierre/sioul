// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Bookmarks page (BookmarksPage.qml) with its folders at the left, the
// folder tree it shares with the Letters page (FolderTree.qml): every
// bookmark first, then each folder with how many it holds, its own folders'
// included; a folder chosen narrows the list to its bookmarks and those
// below, and is kept on this device; the page made again (a new session)
// opens on it; a kept folder gone (removed on another device) clears
// itself to every bookmark once the store answered, never while it is
// still closed. On a stand-in for Sioul, its answers coming after the call
// as Rust's do. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1100
    height: 700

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
                    ? { store: "open", problem: "", folders: mock.folders, bookmarks: mock.bookmarks, categories: [], unread: 0 }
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
        }
    }

    TestCase {
        name: "BookmarksPage"
        when: windowShown

        readonly property var page: holder.item

        function line(path) {
            return findChild(page, "folderNode:" + path)
        }
        // The bookmarks the list shows, by title.
        function titles() {
            return page.rows.map(b => b.title).join(", ")
        }
        function makeAgain() {
            holder.active = false
            holder.active = true
            tryVerify(() => page !== null)
        }

        function init() {
            // Recipes open, as kept on this device (the one tree's folders are shut at first).
            mock.texts = { "tree-open.bookmarks-folder": JSON.stringify(["Recipes"]) }
            mock.store = "open"
            mock.folders = ["Garden", "Recipes", "Recipes/Bread"]
            makeAgain()
            tryVerify(() => page.shown.store === "open" && line("Recipes/Bread") !== null)
            waitForRendering(page)
        }

        function test_every_bookmark_then_each_folder_with_how_many_it_holds() {
            const lines = ["", "Garden", "Recipes", "Recipes/Bread"].map(p => line(p))
            verify(lines.every(l => l !== null && l.visible))
            compare(lines.map(l => findChild(l, "folderCount").text).join(" "), "5 1 3 2")
            compare(line("").text, "bookmarks-all")
            verify(line("").highlighted, "every bookmark, at first")
            compare(page.rows.length, 5)
        }

        // A bookmark dragged from the list onto a folder's line goes into it, as its card's
        // folder field puts it there.
        function test_a_bookmark_dragged_onto_a_folder_goes_into_it() {
            const row = findChild(page, "bookmarkRow:" + page.rows[0].id)
            const to = line("Garden")
            tryVerify(() => row.width > 0 && to.width > 0)
            const a = row.mapToItem(page, 30, row.height / 2)
            const b = to.mapToItem(page, to.width / 2, to.height / 2)
            mock.calls = []
            mousePress(page, a.x, a.y)
            for (let i = 1; i <= 10; i++)
                mouseMove(page, a.x + (b.x - a.x) * i / 10, a.y + (b.y - a.y) * i / 10, 20, Qt.LeftButton)
            tryVerify(() => findChild(page, "bookmarkDragGhost").visible, 2000, "its title follows the pointer")
            tryVerify(() => findChild(to, "folderDrop").containsDrag, 2000, "the folder's line knows it")
            mouseRelease(page, b.x, b.y)
            const change = mock.calls.find(c => c.startsWith("change "))
            verify(change !== undefined, JSON.stringify(mock.calls))
            const args = JSON.parse(change.slice(7))
            compare([args.id, JSON.parse(args.asked).folder], [page.rows.find(r => r.id === args.id).id, "Garden"])
            verify(!findChild(page, "bookmarkDragGhost").visible)
        }

        // A folder chosen: its bookmarks and those below; kept, and the page made again opens on it.
        function test_a_folder_chosen_narrows_the_list_and_is_kept() {
            mouseClick(line("Recipes"))
            compare(page.folder, "Recipes")
            compare(titles(), "Lentil soup, Rye loaf, Sourdough starter", "by name, the head's usual order")
            mouseClick(line("Recipes/Bread"))
            compare(titles(), "Rye loaf, Sourdough starter")
            compare(mock.texts["bookmarks-folder"], "Recipes/Bread")
            makeAgain()
            tryVerify(() => page.shown.store === "open")
            compare(page.folder, "Recipes/Bread", "kept between sessions")
            compare(titles(), "Rye loaf, Sourdough starter")
        }

        // « Nouveau ▸ Un signet vers un fichier… » (main.qml's `bookmark-file`): the new bookmark's
        // side card where you are, in the folder shown, its file's chooser first (`choose`), as a web
        // one's card with no chooser; no form of the page's own (its « Lier à… », TieHold.qml, gone
        // with it on 27 December 2026: the card's own holds the ties).
        function test_a_file_s_bookmark_starts_on_the_side_card_its_chooser_first() {
            root.cards = []
            const folder = page.folder
            page.startAdd({ title: "Bail", tie: "sioul:project/p1" }, "file")
            page.startAdd(null, "web")
            compare(root.cards.length, 2)
            compare(JSON.stringify(root.cards[0]), JSON.stringify({ kind: "bookmark", making: true, fill: { folder: folder, title: "Bail", tie: "sioul:project/p1" }, choose: "file" }))
            compare(JSON.stringify(root.cards[1]), JSON.stringify({ kind: "bookmark", making: true, fill: { folder: folder, title: "", tie: "" } }), "a web one: no chooser")
            compare(findChild(page, "bookmarkAddSave"), null, "no form of its own")
            compare(findChild(page, "formLinkTo"), null)
        }

        // Kept, then removed on another device: back to every bookmark once the store answered;
        // while it is closed, the folder kept is not judged gone.
        function test_a_kept_folder_gone_clears_once_the_store_answers() {
            mock.texts = { "bookmarks-folder": "Recipes/Cakes" }
            mock.store = "wait"
            makeAgain()
            wait(100)
            compare(page.folder, "Recipes/Cakes", "the store closed: not judged")
            compare(mock.texts["bookmarks-folder"], "Recipes/Cakes")
            mock.store = "open"
            page.reload()
            tryCompare(page, "folder", "")
            compare(mock.texts["bookmarks-folder"], undefined, "forgotten")
            compare(page.rows.length, 5)
        }

        // A browser's file: read on the bookmarks' thread, said meanwhile, then the page read again.
        function test_a_browser_s_file_is_read_in() {
            mock.calls = []
            page.importFrom("file:///tmp/bookmarks.html")
            compare(page.line, "bookmarks-import-reading")
            tryVerify(() => mock.calls.length === 2)
            compare(mock.calls[0], 'import {"file":"file:///tmp/bookmarks.html"}')
            verify(mock.calls[1].startsWith("page "))
            compare(page.line, "", "what was added is said in the status line, with Undo")
        }
    }
}
