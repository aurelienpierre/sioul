// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A bookmark's card (BookmarkCard.qml) on a stand-in for Sioul that answers
// its calls at once: it closes by its ✕ at its top right (DialogHead.qml,
// CardClose.qml), its foot keeping Remove alone, with no Close in words.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "cardcheck.js" as CardCheck

Item {
    id: root

    width: 800
    height: 700

    Theme {
        id: testTheme
    }

    // Made up: no real page, no real person.
    QtObject {
        id: mock

        property int tickets: 0
        property string status: ""
        property var copied: []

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
        // Every call answered once the card waits for it.
        function bookmarksCall(action, args) {
            const ticket = ++mock.tickets
            const answer = action === "card"
                ? JSON.stringify({ problem: "", bookmark: { title: "The library's hours", address: "https://library.example.org/hours", file: "", folder: "Town", categories: ["Library"], note: "", links: [] }, captures: [], file_text: "" })
                : ""
            Qt.callLater(() => mock.bookmarksAnswered(ticket, answer))
            return ticket
        }
    }

    Component {
        id: cardComponent

        BookmarkCard {
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "BookmarkCard"
        when: windowShown

        function test_the_card_closes_by_its_cross() {
            const card = createTemporaryObject(cardComponent, root)
            card.show("b1")
            tryVerify(() => card.opened && card.mark !== null)
            compare(card.header.children[0].text, "The library's hours", "its title in its head")
            compare(CardCheck.problems(card.contentItem.parent, { body: card.contentItem }), [])
            verify(CardCheck.all(card.contentItem, c => c.visible === true && c.objectName === "bookmarkRemove").length === 1, "Remove stays")
            CardCheck.all(card.header, c => c.visible === true && CardCheck.cross(c, "ui-close"))[0].clicked()
            tryVerify(() => !card.visible)
        }

        // Its address selects and copies (CopyText.qml, 12 December 2026).
        function test_its_address_copies() {
            const card = createTemporaryObject(cardComponent, root)
            card.show("b1")
            tryVerify(() => card.opened && card.mark !== null)
            const address = CardCheck.all(card.contentItem, c => c.objectName === "bookmarkAddress")[0]
            compare([address.kind, address.text], ["url", "https://library.example.org/hours"])
            verify(address.readOnly && address.selectByMouse)
            address.copy(address.copied)
            compare(mock.copied, ["https://library.example.org/hours"])
            compare(mock.status, "ui-copied")
            card.close()
        }
    }
}
