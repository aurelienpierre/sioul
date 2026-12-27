// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A dated thing's card for a link or a reminder (DatedOpener.qml, main.qml's
// `openDated`), on a stand-in for Sioul and its window: the opening asks a
// kind of its own (`dated-open`), never the one an open DatedCard re-reads
// (`dated-card`, review 89 R89-1); the last asked alone opens; a gone answer
// opens the page once, without asking again; another key's answer, or the
// card's own re-read, is ignored; no `askSaid`, or no kind here, gives false.
// Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    QtObject {
        id: mock

        property var asks: []

        signal answered(string key, string answer)

        function askSaid(kind, json) {
            mock.asks = mock.asks.concat([kind + " " + json])
            return ""
        }
    }

    // A window as main.qml's: a card opened, or the thing opened where it lives,
    // through the opener first (`openThing` → `openDated` → the page).
    QtObject {
        id: fakeWindow

        property var cards: []
        property var pages: []

        function openCard(card, fromCard) {
            fakeWindow.cards = fakeWindow.cards.concat([{ card: card, fromCard: fromCard }])
        }
        function openThing(item, fromCard) {
            if (opener.open(item, fromCard))
                return
            fakeWindow.pages = fakeWindow.pages.concat([{ item: item, fromCard: fromCard }])
        }
    }

    DatedOpener {
        id: opener

        window: fakeWindow
        sioul: mock
    }

    Connections {
        target: mock

        function onAnswered(key, answer) {
            opener.heard(key, answer)
        }
    }

    // Made up: no real paper, letter or budget.
    readonly property var paper: ({ kind: "paper", uri: "sioul:paper/p-1", key: "", title: "Passport" })
    readonly property var letter: ({ kind: "letter", uri: "sioul:letter/l-2", key: "", title: "A letter" })

    function asked(kind, key) {
        return JSON.stringify({ kind: kind, key: key })
    }

    TestCase {
        name: "DatedOpener"

        function init() {
            mock.asks = []
            fakeWindow.cards = []
            fakeWindow.pages = []
            opener.opening = null
        }

        function test_the_opening_asks_its_own_kind() {
            verify(opener.open(root.paper, false))
            compare(mock.asks, ["dated-open " + root.asked("paper", "p-1")])
            // An open DatedCard's re-read of the same thing answers on its own kind: not taken.
            mock.answered("dated-card " + root.asked("paper", "p-1"), JSON.stringify({ there: true }))
            compare(fakeWindow.cards.length, 0)
            mock.answered("dated-open " + root.asked("paper", "p-1"), JSON.stringify({ there: true }))
            compare(fakeWindow.cards.length, 1)
            compare(fakeWindow.cards[0].card.kind, "dated")
            compare(fakeWindow.cards[0].card.datedKind, "paper")
            compare(fakeWindow.cards[0].card.srcKey, "p-1")
            compare(fakeWindow.cards[0].card.title, "Passport")
            compare(fakeWindow.cards[0].fromCard, false)
            compare(opener.opening, null)
        }

        function test_the_last_asked_alone_opens() {
            verify(opener.open(root.paper, false))
            verify(opener.open(root.letter, true))
            mock.answered("dated-open " + root.asked("paper", "p-1"), JSON.stringify({ there: true }))
            compare(fakeWindow.cards.length, 0, "an earlier press answered late opens nothing")
            mock.answered("dated-open " + root.asked("letter", "l-2"), JSON.stringify({ there: true }))
            compare(fakeWindow.cards.length, 1)
            compare(fakeWindow.cards[0].card.datedKind, "letter")
            compare(fakeWindow.cards[0].fromCard, true, "from a card, kept")
            // Its answer said twice opens it once.
            mock.answered("dated-open " + root.asked("letter", "l-2"), JSON.stringify({ there: true }))
            compare(fakeWindow.cards.length, 1)
        }

        function test_a_gone_thing_opens_its_page_once_without_asking_again() {
            verify(opener.open(root.paper, false))
            mock.answered("dated-open " + root.asked("paper", "p-1"), JSON.stringify({ there: false, kind: "paper", key: "p-1" }))
            compare(fakeWindow.cards.length, 0)
            compare(fakeWindow.pages.length, 1)
            compare(fakeWindow.pages[0].item.kind, "paper")
            compare(fakeWindow.pages[0].item.datedGone, true)
            compare(mock.asks.length, 1, "asked once")
            // Nothing read (an answer that is not JSON): the page too.
            verify(opener.open(root.letter, false))
            mock.answered("dated-open " + root.asked("letter", "l-2"), "null")
            compare(fakeWindow.pages.length, 2)
            compare(mock.asks.length, 2)
        }

        function test_another_key_s_answer_is_ignored() {
            verify(opener.open(root.paper, false))
            mock.answered("dated-open " + root.asked("paper", "p-9"), JSON.stringify({ there: true }))
            mock.answered("contact-hours {}", "null")
            compare(fakeWindow.cards.length, 0)
            compare(fakeWindow.pages.length, 0)
            verify(opener.opening !== null, "still waiting for its own")
        }

        function test_nothing_to_ask_gives_false() {
            verify(!opener.open({ kind: "task", uri: "sioul:task/t", key: "t" }, false), "not a dated kind")
            verify(!opener.open({ kind: "budget", uri: "sioul:budget/food", key: "" }, false), "a budget, not its line")
            verify(!opener.open(Object.assign({}, root.paper, { datedGone: true }), false), "gone already")
            compare(mock.asks.length, 0)
            const kept = opener.sioul
            opener.sioul = ({})
            verify(!opener.open(root.paper, false), "no askSaid")
            opener.sioul = kept
            compare(mock.asks.length, 0)
            // A budget's line by its address.
            verify(opener.open({ kind: "budget", uri: "sioul:budget/food/3", key: "" }, false))
            compare(mock.asks, ["dated-open " + root.asked("payment", "sioul:budget/food/3")])
        }
    }
}
