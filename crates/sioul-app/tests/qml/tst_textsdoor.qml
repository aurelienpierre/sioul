// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// How a link opens a conversation of texts (TextsDoor.qml), on stand-ins
// for the window, its Texts page and Sioul. Run by tools/qml-test.sh.

pragma ComponentBehavior: Bound

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    QtObject {
        id: mock

        property bool telephony: false
        property bool readable: true
        property var asked: []
        function texts() {
            return JSON.stringify({ readable: mock.readable })
        }
        function askSaid(kind, json) {
            mock.asked = mock.asked.concat([kind + " " + json])
        }
    }
    QtObject {
        id: texts

        property string openId: ""
        property string reachedText: ""
        function select(id, text) {
            texts.openId = id
            texts.reachedText = text
        }
    }
    QtObject {
        id: host

        property bool open: false
        property var ref: null
        property var leftRef: null
        function leave() {
            host.open = false
            host.ref = null
        }
        function show(ref) {
            host.open = true
            host.ref = ref
        }
    }
    QtObject {
        id: stand

        property int page: 4
        property QtObject textsPage: texts
        property QtObject cardHost: host
        property var cards: []
        property int leaves: 0
        function linkLeaves() {
            stand.leaves += 1
        }
        function openCard(ref, fromCard) {
            stand.cards = stand.cards.concat([ref.srcKey + (fromCard ? " kept" : "")])
        }
    }
    property var system: []
    TextsDoor {
        id: door

        window: stand
        sioul: mock
        outside: url => root.system.push(url)
    }

    TestCase {
        name: "TextsDoor"

        function init() {
            mock.telephony = false
            mock.readable = true
            mock.asked = []
            stand.page = 4
            stand.cards = []
            stand.leaves = 0
            texts.select("", "")
            host.leave()
            door.from = null
            root.system = []
        }
        function answer(found) {
            door.heard(mock.asked[mock.asked.length - 1], JSON.stringify(found))
        }

        // A text: its conversation, at it, once Sioul said where it is; where it was, kept.
        function test_a_text() {
            host.show({ kind: "task", owner: "t" })
            door.openText("sioul:text/a", "", true)
            compare(stand.page, 4, "nothing before the answer")
            compare(stand.leaves, 0)
            answer({ there: true, conversation: "+33199001234", address: "sioul:text/a" })
            compare([stand.page, texts.openId, texts.reachedText], [14, "+33199001234", "sioul:text/a"])
            compare(stand.leaves, 1)
            compare([door.from.page, door.from.card.owner], [4, "t"])
            // Opened by Texts' own doors: its Back is its own.
            door.openTexts("b", "")
            compare(door.from, null)
        }

        // Gone, or a phone that reads no conversation: its card, which says it.
        function test_its_card_else() {
            door.openText("sioul:text/a", "", true)
            answer({ there: false })
            mock.telephony = true
            mock.readable = false
            door.openText("sioul:text/b", "", false)
            compare(stand.cards, ["sioul:text/a kept", "sioul:text/b"])
            door.openTexts("+33199001234", "")
            compare(root.system, ["sms:+33199001234"])
            compare(stand.page, 4)
        }

        // An older text's answer opens nothing once another was asked.
        function test_the_last_asked() {
            door.openText("sioul:text/a", "")
            const first = mock.asked[0]
            door.openText("sioul:text/b", "")
            door.heard(first, JSON.stringify({ there: true, conversation: "a", address: "" }))
            compare(stand.page, 4)
        }
    }
}
