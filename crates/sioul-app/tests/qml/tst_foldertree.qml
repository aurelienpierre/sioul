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

    // A thing of a page being dragged (a bookmark's row).
    Component {
        id: thingMaker

        Item {
            objectName: "aBookmark"
            width: 10
            height: 10
            Drag.keys: ["sioul-bookmark"]
        }
    }

    Component {
        id: dialogMaker

        TreeDialog {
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

        // The Notes page's and Mail's lines: the views before the filet, « Sans dossier » alone taking
        // what is dropped; the folders in the order given; what the page says of a line (its name,
        // its colour, unread, kept on the server); a press on a fold folds it, choosing nothing.
        function test_the_views_come_first_and_the_page_says_more_of_a_line() {
            const looks = {
                "home": { colour: "#0072b2", dotFolded: true, fold: true },
                "home/INBOX": { title: "Inbox", icon: "mail-folder-inbox", dot: true },
                "home/2026": { quiet: true, cloud: true },
                "home/more": { title: "Other folders", fold: true, quiet: true }
            }
            const tree = made({
                all: "Every address", virtuals: [{ path: "/drafts", label: "Drafts", icon: "document-edit" }, { path: "/none", label: "No folder", icon: "view-list-text", takes: true }],
                tops: [{ path: "home", label: "home@example.org", icon: "" }, { path: "work", label: "work@example.org", icon: "" }],
                folders: ["home/INBOX", "home/Bills", "home/2026", "home/more", "home/more/Old"], ordered: true,
                look: path => looks[path] || null, own: path => path === "home/Bills", opensFirst: path => path === "home",
                extras: path => path === "home/2026" ? [{ id: "keep", text: "Keep a copy here" }] : [],
                makes: true, makesIn: path => path !== "home/more", takes: ["sioul-mail"], takesOn: path => path.indexOf("/") > 0
            })
            compare(tree.rows.map(r => r.path), ["", "/drafts", "/none", "home", "home/INBOX", "home/Bills", "home/2026", "home/more", "work"], "in the order given")
            tryVerify(() => line(tree, "work") !== null)
            waitForRendering(tree)
            verify(!findChild(line(tree, ""), "folderFilet").visible && findChild(line(tree, "/none"), "folderFilet").visible, "one filet, under the last view")
            compare([tree.actsOf("/drafts"), tree.extras("/drafts")], [[], []], "a view has no menu")
            compare(line(tree, "home/INBOX").text, "Inbox")
            verify(findChild(line(tree, "home"), "folderColour").visible && findChild(line(tree, "home/INBOX"), "folderDot").visible)
            verify(!findChild(line(tree, "home"), "folderDot").visible, "open: its folders say it")
            verify(findChild(line(tree, "home/2026"), "folderCloud").visible)
            compare(tree.actsOf("home/more"), [])
            compare(tree.places.map(p => p.path), ["home", "home/INBOX", "home/Bills", "home/2026", "home/more/Old", "work"], "a fold is no place")
            const asked = []
            tree.asked.connect((act, path) => asked.push(act + ":" + path))
            tree.openMenu("home/2026", line(tree, "home/2026"))
            const keep = findChild(tree, "folderLineMenu")
            compare(keep.more.length, 1)
            keep.close()
            mouseClick(line(tree, "home/more"))
            compare(tree.selected, "", "a fold chooses nothing")
            tryVerify(() => line(tree, "home/more/Old") !== null)
            tree.toggle("home")
            tryVerify(() => findChild(line(tree, "home"), "folderDot").visible, 1000, "folded, the source says it")
            tree.choose("/none")
            compare(tree.where, "No folder")
            compare(tree.chosenRow.icon, "view-list-text")
            verify(line(tree, "/none").takesThings && !line(tree, "/drafts").takesThings && !line(tree, "home").takesThings)
            verify(!tree.canMove("home/Bills", "/none") && !tree.canMove("home/Bills", "home/more"))
            // A source shut at first, unfolded: kept so.
            verify(!tree.openWith("")["work"])
            tree.toggle("work")
            verify(tree.openWith("")["work"])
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

        // The content at the middle of the chosen line's look, on every kind of line (18 December 2026:
        // the style's padding above it alone pushed it down).
        function test_a_line_s_content_is_at_its_middle() {
            const tree = made({ all: "Every letter", tops: root.states, folders: ["received/Bank"], selected: "received/Bank", makes: true })
            waitForRendering(tree)
            for (const one of ["folderNode:", "folderNode:received", "folderNode:received/Bank", "folderNewLine"]) {
                const it = findChild(tree, one)
                verify(it !== null && it.visible, one)
                const at = it.contentItem.mapToItem(it, 0, it.contentItem.height / 2).y
                verify(Math.abs(at - (it.height - it.bottomInset) / 2) <= 0.5, one + ": " + at + " of " + it.height)
                verify(it.contentItem.height >= it.contentItem.implicitHeight, one + " holds its content")
            }
        }

        // A line clicked is chosen, the page told, and kept on this device; a new tree
        // (the next session) opens on it.
        function test_a_line_chosen_is_kept_and_read_again() {
            const tree = made({ all: "Every bookmark", folders: ["Recipes", "Recipes/Bread"], items: root.bookmarks, keptAs: "bookmarks-folder" })
            const chosen = []
            tree.chosen.connect(path => chosen.push(path))
            // Folders are shut at first (the one tree): Recipes opened.
            tree.toggle("Recipes")
            tryVerify(() => line(tree, "Recipes/Bread") !== null)
            // Laid out before it is clicked.
            waitForRendering(tree)
            verify(!findChild(line(tree, "Recipes/Bread"), "folderCount").visible, "no number on a line")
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

        // The one tree's lines: the virtual line above a filet, with no menu; a source with
        // « Nouveau dossier dedans… » alone; a folder of the person's own with the four acts,
        // in the one order; the line chosen with the rail's bar; the last line makes a folder
        // where the tree says.
        function test_each_line_has_its_menu_and_the_last_line_makes_a_folder() {
            const tree = made({ all: "Every letter", tops: root.states, folders: ["received/Bank"], makes: true, newPlace: "received" })
            const asked = []
            tree.asked.connect((act, path) => asked.push(act + ":" + path))
            tryVerify(() => line(tree, "received/Bank") !== null)
            compare(tree.actsOf(""), [], "the virtual line has no menu")
            compare(tree.actsOf("received"), ["make"])
            compare(tree.actsOf("received/Bank"), ["make", "rename", "move", "delete"])
            verify(findChild(line(tree, ""), "folderFilet").visible, "a filet under the virtual line")
            waitForRendering(tree)
            mouseClick(line(tree, "received/Bank"))
            verify(findChild(line(tree, "received/Bank"), "folderChosenBar").visible)
            verify(findChild(line(tree, "received/Bank"), "folderLineMore").visible, "⋮ on the line chosen")
            const last = findChild(tree, "folderNewLine")
            verify(last.visible)
            compare(last.text, "folder-new")
            mouseClick(last)
            compare(asked, ["make:received"])
            // Without making, no last line and no « Nouveau dossier dedans… ».
            const plain = made({ folders: ["Recipes"] })
            verify(!findChild(plain, "folderNewLine").visible)
            compare(plain.actsOf("Recipes"), ["rename", "move", "delete"])
        }

        // The keys, none of them a letter: down and up, End to the last line and Enter makes a
        // folder there, Enter on a line chooses it, → opens and ← folds, F2 renames, Delete asks.
        function test_the_keys_walk_choose_and_act() {
            const tree = made({ all: "Every bookmark", folders: ["Recipes", "Recipes/Bread", "Garden"], makes: true })
            const asked = []
            tree.asked.connect((act, path) => asked.push(act + ":" + path))
            const lines = findChild(tree, "folderTreeLines")
            lines.forceActiveFocus()
            compare(tree.current, "")
            keyClick(Qt.Key_Down)
            compare(tree.current, "Garden")
            keyClick(Qt.Key_Down)
            compare(tree.current, "Recipes")
            keyClick(Qt.Key_Right)
            verify(tree.rows.some(r => r.path === "Recipes/Bread"), "opened")
            keyClick(Qt.Key_Right)
            compare(tree.current, "Recipes/Bread", "into it")
            keyClick(Qt.Key_Return)
            compare(tree.selected, "Recipes/Bread")
            keyClick(Qt.Key_F2)
            keyClick(Qt.Key_Delete)
            keyClick(Qt.Key_End)
            compare(tree.current, "\n", "the last line")
            keyClick(Qt.Key_Enter)
            compare(asked, ["rename:Recipes/Bread", "delete:Recipes/Bread", "make:"])
            keyClick(Qt.Key_Home)
            compare(tree.current, "")
        }

        // What is open is kept on this device, and read again by a new tree; a source shut is
        // kept with a "-"; the way to the line chosen never folds.
        function test_what_is_open_is_kept() {
            const tree = made({ tops: root.states, folders: ["received/Health", "received/Health/Insurer"], keptAs: "letters-node", fallback: "received" })
            tree.toggle("received/Health")
            tree.toggle("sent")
            compare(mock.texts["tree-open.letters-node"], JSON.stringify(["-sent", "received/Health"]))
            const again = made({ tops: root.states, folders: ["received/Health", "received/Health/Insurer"], keptAs: "letters-node", fallback: "received" })
            verify(again.rows.some(r => r.path === "received/Health/Insurer") && !again.rows.some(r => r.path === "sent/x"))
            again.choose("received/Health/Insurer")
            again.toggle("received/Health")
            verify(again.rows.some(r => r.path === "received/Health/Insurer"), "the way to the line chosen stays open")
        }

        // Drag and drop: a folder of one's own dropped on another line goes inside it (onto a
        // source, its first level), never into itself, a folder it holds, where it is, or the
        // virtual line; the page's own rule holds too (Letters: inside its state). The line
        // under the drag takes the accent's frame; a thing of the page dropped on a line goes in.
        function test_a_folder_dragged_onto_a_line_goes_inside() {
            const tree = made({ all: "every", folders: ["Recipes", "Recipes/Bread", "Garden"], takes: ["sioul-bookmark"] })
            verify(tree.canMove("Recipes", "Garden"))
            verify(!tree.canMove("Recipes", "Recipes") && !tree.canMove("Recipes", "Recipes/Bread"), "never into itself")
            verify(!tree.canMove("Recipes/Bread", "Recipes"), "already there")
            verify(!tree.canMove("Recipes", ""), "the virtual line takes no folder")
            verify(!tree.canMove("", "Garden"), "the virtual line is no folder")
            const moves = []
            tree.moved.connect((path, into) => moves.push(path + ">" + into))
            const from = line(tree, "Garden")
            const to = line(tree, "Recipes")
            tryVerify(() => to.mapToItem(tree, 0, 0).y > from.mapToItem(tree, 0, 0).y, 2000, "the lines laid out")
            const a = from.mapToItem(tree, from.width / 2, from.height / 2)
            const b = to.mapToItem(tree, to.width / 2, to.height / 2)
            mousePress(tree, a.x, a.y)
            for (let i = 1; i <= 10; i++)
                mouseMove(tree, a.x, a.y + (b.y - a.y) * i / 10, 20, Qt.LeftButton)
            tryVerify(() => findChild(tree, "folderDragGhost").visible, 2000, "its name follows the pointer")
            const frame = findChild(to, "folderDrop")
            tryVerify(() => frame.containsDrag, 2000, "the line under the drag knows it")
            tryVerify(() => findChild(tree, "folderNode:Recipes/Bread") !== null, 3000, "a folded line under a drag that stays opens")
            // The lines made anew, laid out under the still pointer.
            tryVerify(() => line(tree, "Recipes/Bread").mapToItem(tree, 0, 0).y > line(tree, "Recipes").mapToItem(tree, 0, 0).y, 2000)
            mouseMove(tree, b.x, b.y + 1, 20, Qt.LeftButton)
            tryVerify(() => findChild(line(tree, "Recipes"), "folderDrop").containsDrag, 2000, "the new line knows the drag")
            mouseRelease(tree, b.x, b.y)
            compare(moves, ["Garden>Recipes"])
            verify(!findChild(tree, "folderDragGhost").visible)
            // Letters: a folder stays in its state.
            const letters = made({ tops: root.states, folders: ["received/Bills", "received/Health", "sent/Town hall"], movesTo: (path, into) => path.split("/")[0] === into.split("/")[0] })
            verify(letters.canMove("received/Bills", "received/Health"))

            verify(!letters.canMove("received/Bills", "sent/Town hall") && !letters.canMove("received/Bills", "sent"), "never into another state")
            verify(!letters.canMove("received", "sent"), "a state is no folder of one's own")
            // A thing of the page dropped on a line.
            const took = []
            tree.took.connect((into, source) => took.push(into + ":" + source.objectName))
            const thing = createTemporaryObject(thingMaker, tree)
            const g = line(tree, "Garden").mapToItem(tree, 20, 10)
            thing.x = g.x
            thing.y = g.y
            thing.Drag.active = true
            thing.Drag.drop()
            thing.Drag.active = false
            compare(took, ["Garden:aBookmark"])
        }

        // The one dialog: « Déplacer vers… » offers the first level and every place but the
        // folder moved and its own; a rename asks the name alone, filled; a new folder its
        // name and « Dans », the place it was asked from chosen; the act is told whole.
        function test_the_dialog_offers_the_places_and_tells_the_act() {
            const tree = made({ folders: ["Recipes", "Recipes/Bread", "Garden"] })
            const dialog = createTemporaryObject(dialogMaker, root, { places: tree.places })
            const acts = []
            dialog.acted.connect((mode, path, name, into) => acts.push([mode, path, name, into].join("|")))
            dialog.ask("move", "Recipes", "")
            compare(dialog.offered.map(p => p.path), ["", "Garden"])
            compare(dialog.offered[0].title, "tree-top")
            dialog.into = "Garden"
            dialog.accept()
            dialog.ask("rename", "Recipes/Bread")
            compare(findChild(dialog, "folderDialogName").text, "Bread")
            verify(!findChild(dialog, "folderDialogInto").visible)
            findChild(dialog, "folderDialogName").text = "Loaves"
            dialog.accept()
            dialog.ask("make", "", "Garden")
            compare(dialog.offered.map(p => p.path), ["", "Garden", "Recipes", "Recipes/Bread"])
            dialog.accept()
            compare(acts.length, 2, "no folder made without a name")
            findChild(dialog, "folderDialogName").text = "Seeds"
            dialog.accept()
            compare(acts, ["move|Recipes||Garden", "rename|Recipes/Bread|Loaves|", "make||Seeds|Garden"])
            dialog.close()
        }
    }
}
