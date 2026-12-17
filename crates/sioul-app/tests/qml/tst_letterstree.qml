// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Letters page's tree (LettersPage.qml, FolderTree.qml, the sidebar the
// Bookmarks page has too): the states in their order and in their words,
// each with the person's own folders inside it and how many letters each
// holds; a line chosen narrows the list, waiting and filed, to its letters
// and those of its folders; it is kept on this device, the page made again
// (a new session) opening on it; a kept line gone (a folder removed in a
// file manager) clears itself to Received once the letters are read. On a
// phone (412 points), the tree folds above the list behind one button
// saying where you are, and nothing passes the screen's edge. A letter
// brought into view from elsewhere shows its state. On a stand-in for
// Sioul. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1100
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: computer

        property bool compact: false
    }
    QtObject {
        id: phone

        property bool compact: true
    }

    QtObject {
        id: mock

        signal lettersChanged
        signal personsChanged

        property var texts: ({})
        // The letters' list read (`letters::View::read`).
        property bool read: true
        // Made up: no real sender, no real person.
        function letter(id, sender, state, folder, received) {
            return { id: id, sender: sender, kind_label: "A letter", received: received, lines: [], problem: "", file: "/stand-in/letters/" + id + ".pdf", deadline: "", task: "", appointment: false, project: "", linked: false, gone: false, waiting: false, persons: [], tags: [], state: state, folder: folder, written: false, reference: "" }
        }
        function letters() {
            return JSON.stringify({
                inbox: "/stand-in/letters/inbox",
                read: mock.read,
                reader: "",
                missing: "",
                projects: [],
                choices: [],
                states: [
                    { id: "received", label: "Received", folders: ["Bank", "Health", "Health/Insurer"] },
                    { id: "sent", label: "Sent", folders: ["Town hall"] },
                    { id: "draft", label: "Drafts", folders: [] }
                ],
                folders: ["Bank", "Health", "Health/Insurer", "Town hall"],
                letters: [
                    mock.letter("w1", "Riverside Mutual", "received", "Health/Insurer", "Monday 7 December"),
                    mock.letter("w2", "Lantern Street Garage", "received", "", "Tuesday 8 December"),
                    mock.letter("w3", "Reply to the garage", "draft", "", "")
                ],
                filed: [
                    { year: "2026", letters: [mock.letter("f1", "Northwind Bank", "received", "Bank", "Friday 6 November"), mock.letter("f2", "Request for a parking permit", "sent", "Town hall", "Monday 2 November"), mock.letter("f3", "Second request", "sent", "Town hall", "Monday 9 November")] },
                    { year: "2025", letters: [mock.letter("f4", "Health centre", "received", "Health", "Friday 12 September 2025")] }
                ]
            })
        }
        function lettersFolder() {
            return "/stand-in/letters"
        }
        property var moves: []
        function letterMoveFolder(state, from, to) {
            mock.moves = mock.moves.concat([state + ":" + from + ">" + to])
        }
        function text(key) {
            return key
        }
        function textCounted(key, n) {
            return key + " " + n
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
    }

    Loader {
        id: wide

        width: 1100
        height: 800
        sourceComponent: LettersPage {
            sioul: mock
            theme: testTheme
            window: computer
        }
    }

    Loader {
        id: narrow

        active: false
        width: 412
        height: 800
        sourceComponent: LettersPage {
            sioul: mock
            theme: testTheme
            window: phone
        }
    }

    TestCase {
        name: "LettersTree"
        when: windowShown

        function line(page, path) {
            return findChild(page, "folderNode:" + path)
        }
        // The letters the page shows, waiting then filed, by their ids.
        function shown(page) {
            return page.filtered.letters.map(l => l.id).concat(...page.filtered.filed.map(y => y.letters.map(l => l.id))).join(" ")
        }
        function made(loader) {
            loader.active = false
            loader.active = true
            tryVerify(() => loader.item !== null && loader.item.loaded)
            waitForRendering(loader.item)
            return loader.item
        }
        // Every item shown past the right edge of `width`: its name and its right edge.
        function past(item, width, found) {
            if (!item || !item.visible)
                return found
            const right = item.mapToItem(root, item.width, 0).x
            if (item.width > 0 && right > width + 0.5)
                found.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                past(kids[i], width, found)
            if (item.contentItem && item.contentItem !== item)
                past(item.contentItem, width, found)
            return found
        }

        function init() {
            mock.texts = {}
            mock.read = true
            narrow.active = false
        }

        // A folder dropped on another line of its state goes inside it, as « Déplacer vers… »
        // does; onto its state, to the state's first level; never into another state.
        function test_a_folder_dropped_moves_inside_its_state() {
            const page = made(wide)
            const tree = findChild(page, "letterTree")
            mock.moves = []
            verify(!tree.canMove("received/Bank", "sent/Town hall") && !tree.canMove("received/Bank", "sent"))
            tree.moved("received/Bank", "received/Health")
            tree.moved("received/Health/Insurer", "received")
            compare(mock.moves, ["received:Bank>Health/Bank", "received:Health/Insurer>Insurer"])
        }

        // The states in their order and words, open at first, each folder under its own state,
        // shut until opened (the one tree), no number on a line.
        function test_the_tree_shows_the_states_then_their_folders() {
            const page = made(wide)
            const tree = findChild(page, "letterTree")
            verify(tree.visible && !tree.folds, "beside the list on a computer")
            const paths = tree.rows.map(r => r.path)
            compare(paths.join(" | "), "received | received/Bank | received/Health | sent | sent/Town hall | draft")
            compare(paths.map(p => line(page, p).text).join(" | "), "Received | Bank | Health | Sent | Town hall | Drafts")
            verify(paths.every(p => !findChild(line(page, p), "folderCount").visible), "no number")
            tree.toggle("received/Health")
            compare(tree.rows.map(r => r.path).indexOf("received/Health/Insurer"), 3, "opened")
            compare(mock.texts["tree-open.letters-node"], JSON.stringify(["received/Health"]), "kept on this device")
            tree.toggle("sent")
            verify(tree.rows.map(r => r.path).indexOf("sent/Town hall") < 0, "a state shut")
            compare(mock.texts["tree-open.letters-node"], JSON.stringify(["-sent", "received/Health"]))
            verify(line(page, "received").highlighted, "Received, at first")
            compare(shown(page), "w1 w2 f1 f4")
        }

        // A line chosen narrows the list, waiting and filed, to it and its folders.
        function test_a_line_chosen_narrows_the_list() {
            const page = made(wide)
            mouseClick(line(page, "received/Health"))
            compare(page.nodeShown, "received/Health")
            compare(shown(page), "w1 f4")
            mouseClick(line(page, "sent"))
            compare(shown(page), "f2 f3")
            compare(page.stateShown, "sent")
            compare(page.folderShown, "")
            mouseClick(line(page, "draft"))
            compare(shown(page), "w3")
            mouseClick(line(page, "received/Bank"))
            compare(shown(page), "f1")
            compare(page.folderShown, "Bank")
        }

        // Kept on this device: the page made again opens on it, the list narrowed.
        function test_the_line_kept_survives_a_new_session() {
            let page = made(wide)
            mouseClick(line(page, "sent/Town hall"))
            compare(mock.texts["letters-node"], "sent/Town hall")
            page = made(wide)
            compare(page.nodeShown, "sent/Town hall")
            wait(50)
            compare(page.nodeShown, "sent/Town hall", "it exists: kept")
            compare(shown(page), "f2 f3")
            verify(line(page, "sent/Town hall").highlighted)
        }

        // Kept, then removed in a file manager: back to Received once the letters are read, forgotten.
        function test_a_line_gone_clears_itself() {
            mock.texts = { "letters-node": "sent/Prefecture" }
            const page = made(wide)
            tryCompare(page, "nodeShown", "received")
            compare(mock.texts["letters-node"], undefined, "forgotten")
            compare(shown(page), "w1 w2 f1 f4")
        }

        // The list unreadable this minute (written by the sync meanwhile): the line kept stays,
        // and clears only once the list reads without it.
        function test_a_list_not_read_keeps_the_line() {
            mock.texts = { "letters-node": "sent/Prefecture" }
            mock.read = false
            let page = made(wide)
            wait(100)
            compare(page.nodeShown, "sent/Prefecture", "not judged")
            compare(mock.texts["letters-node"], "sent/Prefecture")
            mock.read = true
            page.reload()
            tryCompare(page, "nodeShown", "received")
        }

        // A letter brought into view from elsewhere, under another line: its state chosen.
        function test_a_letter_opened_from_elsewhere_shows_its_state() {
            const page = made(wide)
            mouseClick(line(page, "received/Bank"))
            page.openLetter("f2")
            tryCompare(page, "nodeShown", "sent")
            verify(shown(page).indexOf("f2") >= 0)
        }

        // On a phone: folded above the list, behind one button saying where you are;
        // unfolded by it, folded again once a line is chosen; nothing past the screen's edge.
        function test_on_a_phone_the_tree_folds_above_the_list() {
            narrow.active = true
            const page = made(narrow)
            const tree = findChild(page, "letterTree")
            verify(tree.folds && page.compact)
            const fold = findChild(tree, "folderTreeFold")
            const lines = findChild(tree, "folderTreeLines")
            verify(fold.visible && !lines.visible, "folded")
            compare(fold.text, "Received")
            compare(past(page, 412, []).join("; "), "", "nothing past 412 points, folded")
            mouseClick(fold)
            verify(lines.visible)
            waitForRendering(page)
            compare(past(page, 412, []).join("; "), "", "nothing past 412 points, unfolded")
            mouseClick(line(page, "sent/Town hall"))
            verify(!lines.visible, "folded again")
            compare(fold.text, "Sent › Town hall")
            compare(shown(page), "f2 f3")
            compare(mock.texts["letters-node"], "sent/Town hall", "kept as on a computer")
        }
    }
}
