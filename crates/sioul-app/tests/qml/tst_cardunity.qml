// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One geometry for every object's card (card-unity, 24 December 2026): the frame's own
// (CardFrame.qml), at a phone's 412 points and a computer's 1280, measured by the one
// measure every card's test uses (cardunity.js): the bar from the card's top, `cardBar`
// high, its buttons `cardPadding − cardBarInset` from the edges; the title and the body
// `cardPadding` from each side; the links' bar edge to edge, `cardFoot` high, at the very
// bottom. The task and the event are measured in tst_cards.qml, the side card in
// tst_thingcard.qml, the message in its page in tst_mailopen.qml, the note in its page in
// tst_notespage.qml, each by the same measure. A card still known wrong is listed below
// (`known`): it must measure wrong, so that the list empties as cards move onto the frame.
// Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"
import "cardunity.js" as CardUnity

Item {
    id: root

    width: 1400
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""

        signal linksChanged
        signal tiesRead

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function textCounted(key, n) { return key }
        // Its ties, as Rust lists them: none, unless a test gives some.
        property var ties: []
        function related(uri) { return JSON.stringify(mock.ties) }
        function copyText(text) { return true }
    }

    // The window's part a card's host gives it.
    QtObject {
        id: shell

        property bool compact: false
        property var thingShown: null

        function openThing(item) {}
        function linkFrom(source) {}
        function openChain(source) {}
    }

    // The card's place (CardHost.qml): what it came from, back and close. Its own name: a card's
    // « host: host » named the card's own property, never this (a TypeError for each card made).
    QtObject {
        id: placeHost

        property var previous: null
        readonly property var window: shell

        function back() {}
        function close() {}
    }

    // A card on the frame's one anatomy (the event's, the side card's): pilled and light.
    Component {
        id: pilledCard

        CardFrame {
            sioul: mock
            theme: testTheme
            host: placeHost
            typeKind: "event"
            title: "A calm title"
            pilled: true
            light: true
            toolSource: ({ uri: "sioul:event/a", kind: "event", key: "a", title: "A calm title" })

            Label {
                Layout.fillWidth: true
                text: "Its body"
            }
        }
    }

    // A light card that is not pilled (a call's, a date asked's): the same geometry since
    // card-unity's step 5 (its links' bar was inset by the frame's padding, 14 points).
    Component {
        id: lightCard

        CardFrame {
            sioul: mock
            theme: testTheme
            host: placeHost
            typeKind: "call"
            title: "A call"
            when: "Monday"
            light: true
            toolSource: ({ uri: "sioul:call/a", kind: "call", key: "a", title: "A call" })
        }
    }

    // A card neither light nor pilled (a phone's text's, a dose's, a meal's), with its own actions in
    // its foot and a thing to tie: its links' bar is the frame's, under its foot, never in its body.
    Component {
        id: plainCard

        CardFrame {
            sioul: mock
            theme: testTheme
            host: placeHost
            typeKind: "text"
            title: "A text"
            when: "Monday"
            toolSource: ({ uri: "sioul:text/a", kind: "text", key: "a", title: "A text" })
            toolbarName: "textActions"
            actions: [
                Button {
                    objectName: "plainAct"
                    text: "Act"
                }
            ]
        }
    }

    function findIn(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        for (const kid of item.children || []) {
            const found = root.findIn(kid, name)
            if (found)
                return found
        }
        return item.contentItem && item.contentItem !== item ? root.findIn(item.contentItem, name) : null
    }

    TestCase {
        name: "CardUnity"
        when: windowShown

        // The cards still known wrong, by name; each step of card-unity takes its own off.
        readonly property var known: []

        function cleanup() {
            shell.compact = false
            testTheme.compact = false
        }

        function measure(component, name, width) {
            const phone = width < 600
            shell.compact = phone
            testTheme.compact = phone
            const card = createTemporaryObject(component, root, { width: width, height: 800 })
            waitForRendering(card)
            tryVerify(() => card.toolbarItem !== null, 2000, name + ": its links' bar")
            const found = CardUnity.problems(card, { bar: card.barItem, line: card.lineItem, title: card.titleItem, body: card.bodyItem, toolbar: card.toolbarItem }, testTheme)
            return CardUnity.verdict(name + ", " + width, found, known.indexOf(name) >= 0)
        }

        function test_the_frame_s_card_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_the_frame_s_card_holds_the_one_geometry(data) {
            compare(measure(pilledCard, "pilled card", data.width), "")
        }

        function test_a_light_card_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_a_light_card_holds_the_one_geometry(data) {
            compare(measure(lightCard, "light card", data.width), "")
        }

        function test_a_plain_card_holds_the_one_geometry_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_a_plain_card_holds_the_one_geometry(data) {
            compare(measure(plainCard, "plain card", data.width), "")
        }

        // Its links' bar named as the kind's tests know it, its own actions above it, `pad` from
        // each side, and nothing of the body under the links' bar.
        function test_a_plain_card_s_foot_stands_above_its_links_bar() {
            testTheme.compact = false
            const card = createTemporaryObject(plainCard, root, { width: 600, height: 700 })
            waitForRendering(card)
            compare(card.toolbarItem.objectName, "textActions")
            const act = root.findIn(card, "plainAct")
            verify(act !== null && act.visible)
            const at = act.mapToItem(card, 0, 0)
            compare(at.x, testTheme.cardPadding, "its actions `pad` from the left")
            verify(at.y + act.height <= card.toolbarItem.mapToItem(card, 0, 0).y + 0.5, "above the links' bar")
            const body = card.bodyItem.parent.parent
            verify(body.mapToItem(card, 0, body.height).y <= card.toolbarItem.mapToItem(card, 0, 0).y + 0.5, "the body ends above the links' bar")
        }

        // « Liens » with its ties' number: the number after its word on a computer, beside its icon on
        // a phone, never over either (the real profile's review, 24 December 2026), within its button.
        function test_the_ties_number_stands_clear_of_its_word_and_icon_data() {
            return [{ tag: "phone", width: 412 }, { tag: "computer", width: 1280 }]
        }
        function test_the_ties_number_stands_clear_of_its_word_and_icon(data) {
            mock.ties = [{ uri: "mid:a@example.org", kind: "mail", title: "A", how: "tie", found: true }, { uri: "mid:b@example.org", kind: "mail", title: "B", how: "tie", found: true }]
            try {
                const phone = data.width < 600
                shell.compact = phone
                testTheme.compact = phone
                const card = createTemporaryObject(pilledCard, root, { width: data.width, height: 800 })
                waitForRendering(card)
                const ties = root.findIn(card, "thingTies")
                const badge = root.findIn(card, "thingTiesCount")
                verify(badge !== null && badge.visible, "its number")
                compare(badge.children[0].text, "2")
                const at = badge.mapToItem(ties, 0, 0)
                const content = ties.contentItem.implicitWidth
                verify(at.x >= (ties.width + content) / 2 - 0.5, "clear of its " + (phone ? "icon" : "word") + ": " + at.x + " < " + (ties.width + content) / 2)
                verify(at.x >= 0 && at.x + badge.width <= ties.width + 0.5 && at.y >= 0 && at.y + badge.height <= ties.height + 0.5, "within its button")
            } finally {
                mock.ties = []
            }
        }

        // The measure itself: a links' bar inset as the message's was (14 points on its sides,
        // 14 above the card's bottom) is said, part by part; one in place, nothing.
        function test_the_measure_says_what_is_off() {
            const box = Qt.createQmlObject("import QtQuick; Item { width: 412; height: 800; Item { objectName: 'bar'; width: 412 - 12; x: 6; height: 48 } Item { objectName: 'foot'; x: 14; y: 800 - 14 - 52; width: 412 - 28; height: 52 } }", root)
            const bar = box.children[0]
            const foot = box.children[1]
            testTheme.compact = true
            const said = CardUnity.problems(box, { bar: bar, toolbar: foot }, testTheme)
            compare(said, ["toolbar x = 14, not 0", "toolbar right = 398, not 412", "toolbar bottom = 786, not 800"])
            foot.x = 0
            foot.width = 412
            foot.y = 800 - 52
            compare(CardUnity.problems(box, { bar: bar, toolbar: foot }, testTheme), [])
            // The heights (review 38 R38-3): a line 8 under the bar, a title 8 under the line, as the
            // note's and the message's were; at the bar's bottom and `cardTitleGap` under it, nothing.
            const tall = Qt.createQmlObject("import QtQuick; Item { width: 412; height: 800; Item { width: 412 - 12; x: 6; height: 48 } Item { y: 56; width: 412; height: 1 } Item { x: 10; y: 65; width: 412 - 20; height: 24 } }", root)
            const [top, line, title] = [tall.children[0], tall.children[1], tall.children[2]]
            compare(CardUnity.problems(tall, { bar: top, line: line, title: title }, testTheme), ["line y = 56, not 48", "title y = 65, not 62"])
            line.y = 48
            title.y = 48 + 1 + testTheme.cardTitleGap
            compare(CardUnity.problems(tall, { bar: top, line: line, title: title }, testTheme), [])
            tall.destroy()
            compare(CardUnity.verdict("message", [], true), "message: measured right, but listed as still wrong: take it off the list")
            compare(CardUnity.verdict("message", ["x"], true), "")
            box.destroy()
        }
    }
}
