// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The folder tree (FolderNodes.qml, FolderTree.qml), the one implementation
// behind the Notes page's list (NotesPage.qml), the Bookmarks page's
// sidebar (BookmarksPage.qml) and the Letters page's (LettersPage.qml):
// - the lines: folders by name, case aside, each before what lies in it, a
//   folder named only by what lies in it made too, each folded until
//   opened where the page folds them (Notes), every one shown otherwise;
//   "every bookmark" first; tops (Letters' states) in their own order with
//   their labels; how many each holds, its folders' included;
// - the sidebar: a line clicked is chosen and kept on this device, the
//   kept one read again by a new tree (a new session), one gone cleared
//   once the page's data is read, never before; on a phone, folded behind
//   one button saying where you are, folded again once a line is chosen.
// On a stand-in for Sioul. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 700

    Theme {
        id: testTheme
    }

    // Sioul's words by their keys, and the view's kept words, as `work::view_text` keeps them.
    QtObject {
        id: mock

        property var texts: ({})
        property var written: []

        function text(key) {
            return key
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
            mock.written = mock.written.concat([name + "=" + value])
        }
    }

    FolderNodes {
        id: nodes
    }

    // Made up: no real organisation, no real person.
    readonly property var bookmarks: [
        { id: "b1", folder: "Recipes" },
        { id: "b2", folder: "Recipes/Bread" },
        { id: "b3", folder: "Recipes/Bread" },
        { id: "b4", folder: "" },
        { id: "b5", folder: "Garden" }
    ]
    readonly property var states: [
        { path: "received", label: "Received", icon: "mail-folder-inbox" },
        { path: "sent", label: "Sent", icon: "mail-folder-sent" },
        { path: "draft", label: "Drafts", icon: "document-edit" }
    ]

    Component {
        id: treeMaker

        FolderTree {
            width: 260
            height: 400
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "FolderTree"
        when: windowShown

        // A tree made as a page makes it, on this window: destroyed after the test.
        function made(properties) {
            const tree = createTemporaryObject(treeMaker, root, properties)
            verify(tree !== null)
            return tree
        }

        function line(tree, path) {
            return findChild(tree, "folderNode:" + path)
        }

        function init() {
            mock.texts = {}
            mock.written = []
        }

        // The Notes page's lines: folders first by name, case aside, then the notes
        // where they lie; a folder only named by a note is made; folded until opened.
        function test_the_notes_lines_fold_with_their_notes_inside() {
            const notes = [
                { path: "top.md", folder: "" },
                { path: "Projects/plan.md", folder: "Projects" },
                { path: "archive/2025/old.md", folder: "archive/2025" },
                { path: "Ideas/Deep/one.md", folder: "Ideas/Deep" }
            ]
            const folded = nodes.rows({ folders: ["Projects", "Empty"], items: notes, folderOf: n => n.folder, open: {}, withItems: true })
            compare(folded.map(r => r.type === "item" ? r.item.path : r.path + (r.open ? "▾" : "▸")).join(" | "), "archive▸ | Empty▸ | Ideas▸ | Projects▸ | top.md")
            compare(folded.map(r => r.depth).join(""), "00000")
            compare(folded.find(r => r.path === "Empty").children, false, "an empty folder has nothing to unfold")
            const open = nodes.rows({ folders: ["Projects", "Empty"], items: notes, folderOf: n => n.folder, open: { "archive": true, "archive/2025": true, "Projects": true }, withItems: true })
            compare(open.map(r => (r.type === "item" ? r.item.path : r.path) + ":" + r.depth).join(" | "),
                    "archive:0 | archive/2025:1 | archive/2025/old.md:2 | Empty:0 | Ideas:0 | Projects:0 | Projects/plan.md:1 | top.md:0")
        }

        // Every bookmark first, with all of them; each folder with what it holds and below.
        function test_the_bookmarks_lines_count_what_each_folder_holds() {
            const rows = nodes.rows({ all: "Every bookmark", folders: ["Recipes", "Recipes/Bread", "Garden", "Empty"], items: root.bookmarks })
            compare(rows.map(r => r.path + "=" + r.count + "@" + r.depth).join(" | "), "=5@0 | Empty=0@0 | Garden=1@0 | Recipes=3@0 | Recipes/Bread=2@1")
            compare(rows[0].title, "Every bookmark")
            verify(rows[0].top && !rows[1].top)
        }

        // Letters' states first, in their own order, with their words and icons; their folders under them.
        function test_tops_keep_their_order_and_their_words() {
            const letters = [{ node: "sent/Town hall" }, { node: "received" }, { node: "received/Bank" }, { node: "sent/Town hall" }]
            const rows = nodes.rows({ tops: root.states, folders: ["received/Bank", "sent/Town hall", "received/Health/Insurer"], items: letters, folderOf: l => l.node })
            compare(rows.map(r => r.path).join(" | "), "received | received/Bank | received/Health | received/Health/Insurer | sent | sent/Town hall | draft")
            compare(rows.map(r => r.title).join(" | "), "Received | Bank | Health | Insurer | Sent | Town hall | Drafts")
            compare(rows.map(r => r.count).join(" "), "2 1 0 0 2 2 0")
            compare(rows[0].icon, "mail-folder-inbox")
            verify(rows[0].top && !rows[1].top && rows[4].top)
        }

        // A line clicked is chosen, the page told, and kept on this device; a new tree
        // (the next session) opens on it.
        function test_a_line_chosen_is_kept_and_read_again() {
            const tree = made({ all: "Every bookmark", folders: ["Recipes", "Recipes/Bread"], items: root.bookmarks, keptAs: "bookmarks-folder" })
            const chosen = []
            tree.chosen.connect(path => chosen.push(path))
            tryVerify(() => line(tree, "Recipes/Bread") !== null)
            // Laid out before it is clicked.
            waitForRendering(tree)
            compare(findChild(line(tree, "Recipes/Bread"), "folderCount").text, "2")
            mouseClick(line(tree, "Recipes/Bread"))
            compare(tree.selected, "Recipes/Bread")
            compare(chosen, ["Recipes/Bread"])
            verify(line(tree, "Recipes/Bread").highlighted && !line(tree, "").highlighted)
            compare(mock.texts["bookmarks-folder"], "Recipes/Bread")
            const again = made({ all: "Every bookmark", folders: ["Recipes", "Recipes/Bread"], items: root.bookmarks, keptAs: "bookmarks-folder" })
            compare(again.selected, "Recipes/Bread", "read again in a new session")
            wait(50)
            compare(again.selected, "Recipes/Bread", "it exists: kept")
            // Back to everything: kept as none.
            waitForRendering(again)
            mouseClick(line(again, ""))
            compare(mock.texts["bookmarks-folder"], undefined)
        }

        // A kept line gone (renamed or removed elsewhere): cleared to the fallback and
        // forgotten, once the page's data is read; while it is not, kept as it is.
        function test_a_kept_line_gone_clears_once_the_data_is_read() {
            mock.texts = { "letters-node": "received/Gone" }
            const tree = made({ tops: root.states, folders: [], fallback: "received", keptAs: "letters-node", ready: false })
            compare(tree.selected, "received/Gone")
            wait(50)
            compare(tree.selected, "received/Gone", "not judged before the data is read")
            compare(mock.written, [])
            tree.folders = ["received/Bank"]
            tree.ready = true
            tryCompare(tree, "selected", "received")
            compare(mock.texts["letters-node"], undefined, "forgotten")
            compare(mock.written, ["letters-node="])
        }

        // On a phone: one button saying where you are; the lines unfold under it and
        // fold again once one is chosen, which the button then says.
        function test_on_a_phone_the_tree_folds_behind_one_button() {
            const tree = made({ tops: root.states, folders: ["sent/Town hall"], fallback: "received", folds: true })
            const fold = findChild(tree, "folderTreeFold")
            const lines = findChild(tree, "folderTreeLines")
            waitForRendering(tree)
            verify(fold.visible && !lines.visible)
            compare(fold.text, "Received")
            mouseClick(fold)
            verify(tree.unfolded && lines.visible && fold.checked)
            tryVerify(() => line(tree, "sent/Town hall") !== null)
            waitForRendering(tree)
            mouseClick(line(tree, "sent/Town hall"))
            compare(tree.selected, "sent/Town hall")
            verify(!tree.unfolded && !lines.visible && !fold.checked)
            compare(fold.text, "Sent › Town hall")
        }

        // Every line says its name and how many it holds to a screen reader; an empty folder no number.
        function test_each_line_is_named() {
            const tree = made({ all: "Every bookmark", folders: ["Recipes", "Empty"], items: root.bookmarks })
            tryVerify(() => line(tree, "Empty") !== null)
            compare(line(tree, "").Accessible.name, "Every bookmark, 5")
            compare(line(tree, "Empty").Accessible.name, "Empty")
            verify(!findChild(line(tree, "Empty"), "folderCount").visible)
        }
    }
}
