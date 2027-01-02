// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Links and Back whose openings come a turn later, as the window ties them (main.qml):
// ThingOpener, DatedOpener, TextsDoor and LinkTrail, on stand-ins for Sioul, the card host
// and the pages. Mail's own are in tst_openmail.qml. Run by tools/qml-test.sh.

pragma ComponentBehavior: Bound

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 400
    height: 400

    QtObject {
        id: mock

        property string status: ""
        property bool telephony: false
        property var asked: []
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function linkTarget(source, uri) {
            return "null"
        }
        function askSaid(kind, args) {
            mock.asked = mock.asked.concat([kind + " " + args])
            return ""
        }
    }
    QtObject {
        id: agenda

        function keptState() {
            return { at: 0 }
        }
    }
    // The conversations, as TextsPage.qml opens and leaves them.
    QtObject {
        id: texts

        property string openId: ""
        readonly property bool canGoBack: texts.openId !== ""
        function select(id, text) {
            texts.openId = id
        }
        function choose(id) {
            stand.textsFrom = null
            stand.openedByHand()
            texts.openId = id
        }
        function keptState() {
            return { open: texts.openId }
        }
        function restoreState(state) {
            if (state.open)
                texts.openId = state.open
        }
        function back() {
            const linked = !!stand.textsFrom || stand.cameByLink
            if (!linked || trail.back() !== true || stand.shownPage !== texts)
                texts.openId = ""
        }
    }
    QtObject {
        id: host

        property var ref: null
        property var previous: null
        property var older: []
        property var leftRef: null
        readonly property bool open: host.ref !== null
        function show(ref) {
            host.previous = null
            host.ref = ref
        }
        function follow(ref) {
            host.previous = host.ref
            host.ref = ref
        }
        function close() {
            host.show(null)
        }
        function back() {
            host.ref = host.previous
            host.previous = null
        }
        function leave() {
            if (!stand.compact || !host.open)
                return
            host.leftRef = host.ref
            Qt.callLater(() => host.leftRef = null)
            host.close()
        }
    }
    QtObject {
        id: stand

        property bool compact: true
        property int page: 4
        property var all: ({ 4: agenda, 9: agenda, 14: texts })
        readonly property var shownPage: stand.all[stand.page] || null
        property QtObject cardHost: host
        property var textsPage: texts
        property alias textsFrom: door.from
        readonly property bool cameByLink: trail.cameByLink
        property var opened: []
        onPageChanged: {
            host.leave()
            trail.pageLeft()
            if (stand.page !== 14)
                stand.textsFrom = null
        }
        function openedByHand() {
            trail.byHand()
        }
        function linkLeaves(title) {
            trail.leaving(title)
        }
        function openDated(item, fromCard) {
            return dated.open(item, fromCard)
        }
        function openThing(item, fromCard) {
            opener.open(item, fromCard)
        }
        function openCard(ref, fromCard) {
            if (fromCard === true && host.open)
                host.follow(ref)
            else
                host.show(ref)
        }
        function openText(address, title, fromCard) {
            door.openText(address, title, fromCard)
        }
        function openPage(kind, key) {
            trail.leaving("")
            host.leave()
            stand.page = 9
            stand.opened = stand.opened.concat([key])
        }
    }
    LinkTrail {
        id: trail

        window: stand
    }
    DatedOpener {
        id: dated

        window: stand
        sioul: mock
    }
    ThingOpener {
        id: opener

        window: stand
        sioul: mock
    }
    TextsDoor {
        id: door

        window: stand
        sioul: mock
        function read() {
            return true
        }
    }

    TestCase {
        name: "BackWalks"
        when: windowShown

        function init() {
            stand.compact = true
            host.close()
            stand.page = 4
            settle()
            trail.clear()
            texts.openId = ""
            stand.textsFrom = null
            stand.opened = []
        }
        function settle() {
            wait(0)
            tryCompare(trail, "moving", false)
        }
        function last() {
            return mock.asked[mock.asked.length - 1]
        }

        // A phone: a dated card opened from a card keeps it, though its answer comes later.
        function test_a_dated_card_keeps_the_card_it_came_from() {
            host.show({ kind: "task", title: "Form" })
            // The link says nothing of the card it is pressed in: on a phone, the card covers all else.
            opener.open({ kind: "paper", uri: "sioul:paper/p", key: "" }, false)
            settle()
            dated.heard(last(), '{"there":true}')
            compare([host.ref.kind, host.previous.title], ["dated", "Form"])
            trail.stepBack()
            compare(host.ref.title, "Form")
        }

        // No card of its own: its page opens, and Back gives the card under it again.
        function test_a_page_opened_later_gives_the_card_back() {
            host.show({ kind: "task", title: "Form" })
            opener.open({ kind: "contract", uri: "sioul:contract/c", key: "" }, true)
            settle()
            verify(host.open && !trail.any)
            dated.heard(last(), '{"there":false}')
            settle()
            compare([stand.page, stand.opened[0], host.open], [9, "c", false])
            trail.stepBack()
            compare([stand.page, host.ref.title], [4, "Form"])
        }

        // A link to what the page under the card already shows: the card comes back.
        function test_the_page_under_the_card() {
            host.show({ kind: "task", title: "Form" })
            stand.linkLeaves("")
            host.leave()
            settle()
            verify(trail.any)
            trail.stepBack()
            compare([stand.page, host.ref.title], [4, "Form"])
        }

        // Another page chosen before the answer: nothing opens over it.
        function test_an_answer_too_late_opens_nothing() {
            door.openText("sioul:text/t", "", false)
            const asked = last()
            opener.waiting = { item: {}, fromCard: false }
            // As main.qml does when the page changes by hand.
            opener.drop()
            door.opening = null
            door.heard(asked, '{"there":true,"conversation":"+33199000000","address":"sioul:text/t"}')
            compare([stand.page, opener.waiting], [4, null])
        }

        // The list of conversations, one by a link, another by hand: one step at each Back.
        function test_conversations_one_step_at_a_time() {
            for (const compact of [false, true]) {
                init()
                stand.compact = compact
                stand.linkLeaves("")
                stand.page = 14
                settle()
                stand.linkLeaves("")
                door.openTexts("+33199000001", "", { page: 14, card: null })
                settle()
                compare(trail.steps.length, 2)
                texts.back()
                settle()
                compare([stand.page, texts.openId, trail.steps.length], [14, "", 1])
                texts.choose("+33199000002")
                texts.back()
                compare([stand.page, texts.openId], [14, ""], "its list, not where the link was")
                trail.stepBack()
                settle()
                compare(stand.page, 4)
            }
        }
    }
}
