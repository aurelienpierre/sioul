// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A bookmark's own block on its side card (BookmarkBlock.qml, card-unity
// step 12: the captures moved from BookmarkCard.qml) on a stand-in for Sioul
// that answers its calls at once: its address selects and copies; a
// capture's Read shows its text in the block; Keep, the agents' switch and
// Remove go to the bookmarks' thread, the card read again after; a capture
// asked as the card opens (the capture bar's « Lire ») is read once; a
// file's bookmark shows its name and its text, and no captures. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck

Item {
    id: root

    width: 600
    height: 800

    Theme {
        id: testTheme
    }

    // Made up: no real page, no real person.
    QtObject {
        id: mock

        property int tickets: 0
        property string status: ""
        property var copied: []
        property var file: ({})
        // The calls asked, in order: {action, args}.
        property var calls: []

        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }

        signal bookmarksAnswered(int ticket, string answer)

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        // Every call answered a moment later, as the bookmarks' thread does.
        function bookmarksCall(action, args) {
            mock.calls = mock.calls.concat([{ action: action, args: JSON.parse(args) }])
            const ticket = ++mock.tickets
            const answer = action === "file-open" ? JSON.stringify(mock.file) : action === "capture-text" ? JSON.stringify({ problem: "", text: "| Day | Hours |\n| Monday | closed |" }) : ""
            Qt.callLater(() => mock.bookmarksAnswered(ticket, answer))
            return ticket
        }
    }

    readonly property var web: ({
        address: "https://library.example.org/hours", file: "", title: "The library's hours", folder: "Town", categories: ["Library"], note: "", file_text: "",
        captures: [
            { id: "c2", line: "Captured 2026-12-20 · 3 pages", ended: "ended", pages: 3, keep: false, signed: false, open: true, site: "" },
            { id: "c1", line: "Captured 2026-11-02 · 1 page", ended: "ended", pages: 1, keep: true, signed: true, open: false, site: "Town hall" }
        ]
    })

    Component {
        id: blockComponent

        BookmarkBlock {
            width: 560
            sioul: mock
            theme: testTheme
            bookmarkId: "b1"
        }
    }

    TestCase {
        name: "BookmarkBlock"
        when: windowShown

        function init() {
            mock.calls = []
            mock.copied = []
            mock.status = ""
        }

        // Its address selects and copies (CopyText.qml, 12 December 2026).
        function test_its_address_copies() {
            const block = createTemporaryObject(blockComponent, root, { record: root.web })
            const address = CardCheck.all(block, c => c.objectName === "bookmarkAddress")[0]
            compare([address.kind, address.text], ["url", "https://library.example.org/hours"])
            verify(address.readOnly && address.selectByMouse)
            address.copy(address.copied)
            compare(mock.copied, ["https://library.example.org/hours"])
            compare(mock.status, "ui-copied")
        }

        // Read shows the capture's text in the block, from the bookmarks' thread; Keep and
        // Remove are said to it, each followed by the card read again; a capture made in a
        // site's sign-in has its agents' switch.
        function test_a_capture_is_read_kept_and_removed() {
            const block = createTemporaryObject(blockComponent, root, { record: root.web })
            let changed = 0
            block.changed.connect(() => changed += 1)
            const reads = CardCheck.all(block, c => c.objectName === "captureReadCard" && c.visible)
            compare(reads.length, 2, "Read on each capture")
            reads[0].clicked()
            tryVerify(() => block.reading !== null)
            compare(mock.calls[0], { action: "capture-text", args: { bookmark: "b1", id: "c2" } })
            const text = CardCheck.all(block, c => c.objectName === "captureText")[0]
            verify(text.visible && text.text.indexOf("Monday") >= 0)
            block.captureSet("c2", "keep")
            tryVerify(() => changed === 1, 2000, "the card read again")
            compare(mock.calls[1], { action: "capture-set", args: { bookmark: "b1", id: "c2", what: "keep" } })
            block.captureSet("c1", "remove")
            tryVerify(() => changed === 2)
            compare(mock.calls[2].args.what, "remove")
            const switches = CardCheck.all(block, c => c instanceof Switch && c.visible)
            compare(switches.length, 1, "the signed capture's switch alone")
            compare(switches[0].text, "bookmarks-capture-signed:Town hall")
        }

        // A file's: Open asks for its copy in clear, handed on to be opened; why not is said.
        function test_a_file_opens() {
            const block = createTemporaryObject(blockComponent, root, { record: { address: "", file: "Lease 2026.pdf", captures: [] } })
            const opened = []
            block.fileOpened.connect(url => opened.push(url))
            const button = CardCheck.all(block, c => c.objectName === "bookmarkOpenFile")[0]
            verify(button.visible)
            mock.file = { url: "file:///run/Lease%202026.pdf", problem: "" }
            button.clicked()
            tryVerify(() => opened.length === 1)
            compare(opened[0], "file:///run/Lease%202026.pdf")
            compare(mock.calls[0], { action: "file-open", args: { id: "b1" } })
            mock.file = { url: "", problem: "gone" }
            button.clicked()
            tryCompare(block, "problem", "gone")
            compare(opened.length, 1)
            block.record = root.web
            verify(!button.visible)
        }

        // An answer that comes once the card shows another bookmark says nothing there.
        function test_an_answer_is_its_own_bookmark_s() {
            const block = createTemporaryObject(blockComponent, root, { record: root.web })
            block.captureSet("c1", "remove")
            const ticket = mock.tickets
            block.bookmarkId = "b2"
            mock.bookmarksAnswered(ticket, "not removed")
            compare(block.problem, "")
        }

        // The capture bar's « Lire »: the capture asked is read once its card's record holds it.
        function test_a_capture_asked_is_read_as_the_card_opens() {
            const block = createTemporaryObject(blockComponent, root, { asked: "c1" })
            compare(mock.calls.length, 0, "nothing read before the record came")
            block.record = root.web
            tryVerify(() => block.reading !== null && block.reading.id === "c1")
            compare(mock.calls.filter(c => c.action === "capture-text").length, 1)
            block.record = Object.assign({}, root.web)
            compare(mock.calls.filter(c => c.action === "capture-text").length, 1, "read once")
        }

        // Made with its record and the capture asked at once (the card's block, made once the
        // card is read): read; asked again after "" (the card opened again by « Lire »): read again.
        function test_a_capture_asked_with_its_record_is_read_and_again() {
            const block = createTemporaryObject(blockComponent, root, { record: root.web, asked: "c2" })
            tryVerify(() => block.reading !== null && block.reading.id === "c2")
            compare(mock.calls.filter(c => c.action === "capture-text").length, 1)
            block.asked = ""
            block.asked = "c2"
            tryVerify(() => mock.calls.filter(c => c.action === "capture-text").length === 2, 2000, "asked again: read again")
        }

        // A file's bookmark: its name and its text, no captures.
        function test_a_file_shows_its_name_and_text() {
            const block = createTemporaryObject(blockComponent, root, { record: { address: "", file: "Lease.pdf", title: "Lease", folder: "", categories: [], note: "", file_text: "The lease's text.", captures: [] } })
            const address = CardCheck.all(block, c => c.objectName === "bookmarkAddress")[0]
            compare([address.kind, address.text], ["plain", "Lease.pdf"])
            verify(CardCheck.all(block, c => c.visible && c.text === "The lease's text.").length === 1, "its text")
            compare(CardCheck.all(block, c => c.visible && (c.objectName === "captureReadCard" || c.text === "bookmarks-card-captures" || c.text === "bookmarks-no-capture")).length, 0, "no captures for a file")
        }
    }
}
