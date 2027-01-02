// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The contact card of whoever sent a message (SenderCard.qml, SenderButton.qml), on a stand-in
// for Sioul, at a computer's width and a phone's: a known sender's card opens at once, no sheet
// shown; an unknown one's sheet says the number the message gives and offers a new card filled
// with it, or a card to add it to, searched by name; nothing is written before a press, and then
// one line on the card chosen, which opens once it is written; a refusal stays said, the sheet
// open; a letter's sender known without its address: their card, or the address added; an answer
// for the sender asked about before is let go; an address nothing proves is said so. Who is
// found, and the lines a card keeps, are tested in the app (sendercard.rs). Fiction only.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1100
    height: 760

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property var acts: []
        property var writes: []

        signal actedOff(string token, string answer)
        signal thingWritten(string token, string text)

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function actOff(token, act, json) {
            mock.acts = mock.acts.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        function addToContact(token, id, field, value) {
            mock.writes = mock.writes.concat([{ token: token, id: id, field: field, value: value }])
        }
        // The last act asked, answered.
        function answer(what) {
            mock.actedOff(mock.acts[mock.acts.length - 1].token, JSON.stringify(what))
        }
    }

    QtObject {
        id: fakeWindow

        property var opened: []
        property var started: []
        property var asked: []
        readonly property QtObject cardHost: QtObject {
            function startNew(kind, fill) {
                fakeWindow.started = fakeWindow.started.concat([{ kind: kind, fill: fill }])
            }
        }

        function openCard(what, follow) {
            fakeWindow.opened = fakeWindow.opened.concat([[what.kind, what.srcKey, follow]])
        }
        function openSender(who) {
            fakeWindow.asked = fakeWindow.asked.concat([who])
        }
    }

    SenderCard {
        id: sheet

        sioul: mock
        theme: testTheme
        window: fakeWindow
    }

    SenderButton {
        id: button

        sioul: mock
        theme: testTheme
        window: fakeWindow
    }

    function all(item, name, out) {
        out = out || []
        for (let i = 0; i < item.children.length; i++) {
            if (item.children[i].objectName === name && item.children[i].visible)
                out.push(item.children[i])
            root.all(item.children[i], name, out)
        }
        return out
    }
    function find(name) {
        return root.all(root.Overlay.overlay, name)[0] || null
    }

    // What `sendercard::found` says of a number nobody has, and of a letter's sender.
    readonly property var unknown: ({ field: "phones", value: "01 99 00 12 34", name: "", key: "", card: "", whole: false, near: [], fill: { phones: [{ label: "", value: "01 99 00 12 34" }] } })
    readonly property var water: ({ field: "addresses", value: "12 rue Haute\n69006 LYON", name: "Example Water", key: "/w.vcf", card: "Example Water", whole: false, near: [{ key: "/w.vcf", name: "Example Water", detail: "Contacts" }], fill: {} })

    TestCase {
        name: "SenderCard"
        when: windowShown

        function init() {
            mock.acts = []
            mock.writes = []
            mock.status = ""
            fakeWindow.opened = []
            fakeWindow.started = []
            root.Window.window.width = 1100
            testTheme.touch = false
        }
        function cleanup() {
            sheet.close()
            tryCompare(sheet, "visible", false)
        }
        function shown(who, what) {
            sheet.ask(who)
            mock.answer(what)
            tryCompare(sheet, "opened", true)
        }

        function test_the_button_asks_for_its_sender_alone() {
            compare(button.visible, false, "nobody: no button")
            button.who = { text: "sioul:text/one" }
            compare(button.visible, true)
            button.clicked()
            compare(fakeWindow.asked, [{ text: "sioul:text/one" }])
            button.who = null
        }

        function test_a_known_sender_s_card_opens_at_once() {
            sheet.ask({ text: "sioul:text/one" })
            compare(mock.acts[0].act, "sender-card")
            compare(mock.acts[0].args, { verb: "find", text: "sioul:text/one" })
            mock.answer(Object.assign({}, root.unknown, { key: "/lou.vcf", card: "Lou", whole: true }))
            compare(fakeWindow.opened, [["contact", "/lou.vcf", false]])
            compare(sheet.visible, false)
            compare(mock.writes, [])
        }

        function test_an_unknown_number_fills_a_new_card() {
            shown({ text: "sioul:text/one", tie: "sioul:text/one" }, root.unknown)
            compare(root.find("senderValue").text, "01 99 00 12 34")
            compare(root.find("senderOpen"), null)
            compare(root.find("senderUnproven"), null)
            compare(root.find("senderAdd"), null, "no card chosen: nothing to add to")
            root.find("senderNew").clicked()
            compare(fakeWindow.started, [{ kind: "contact", fill: { phones: [{ label: "", value: "01 99 00 12 34" }], tie: "sioul:text/one" } }])
            compare(mock.writes, [], "the new card is written by its own side card")
        }

        function widths() {
            return [{ tag: "computer", width: 1100, touch: false }, { tag: "phone", width: 360, touch: true }]
        }
        function test_the_number_is_added_to_a_card_you_have_data() { return widths() }
        function test_the_number_is_added_to_a_card_you_have(data) {
            root.Window.window.width = data.width
            tryCompare(root.Overlay.overlay, "width", data.width)
            testTheme.touch = data.touch
            shown({ text: "sioul:text/one" }, root.unknown)
            const query = root.find("senderSearch")
            query.text = "lou"
            query.accepted()
            compare(mock.acts[1].args, { verb: "search", query: "lou", field: "phones", value: "01 99 00 12 34" })
            mock.answer({ cards: [{ key: "/lou.vcf", name: "Lou Exemple with a long name that a phone cuts", detail: "lou@example.org" }, { key: "/b.vcf", name: "Lou B", detail: "" }] })
            tryVerify(() => root.all(root.Overlay.overlay, "senderChoice").length === 2)
            const rows = root.all(root.Overlay.overlay, "senderChoice")
            for (const row of rows) {
                tryVerify(() => row.mapToItem(null, 0, 0).x >= 0 && row.mapToItem(null, row.width, 0).x <= data.width, 1000, "within the window")
                verify(!data.touch || row.height >= 48, "a finger's height")
            }
            rows[0].clicked()
            tryVerify(() => root.find("senderAdd") !== null)
            compare(mock.writes, [], "nothing before its press")
            root.find("senderAdd").clicked()
            root.find("senderAdd").clicked()
            compare(mock.writes.length, 1, "once")
            compare([mock.writes[0].id, mock.writes[0].field, mock.writes[0].value], ["/lou.vcf", "phones", "01 99 00 12 34"])
            mock.thingWritten("another", "{}")
            compare(sheet.opened, true)
            mock.thingWritten(mock.writes[0].token, JSON.stringify({ now: "/moved.vcf", problem: "" }))
            compare(fakeWindow.opened, [["contact", "/moved.vcf", false]], "the card the line went to")
        }

        // A landline on two people's cards: one is chosen and opened, nothing is added.
        function test_one_number_on_several_cards_is_chosen_from() {
            shown({ text: "sioul:text/one" }, Object.assign({}, root.unknown, { holders: [{ key: "/a.vcf", name: "Lou", detail: "" }, { key: "/b.vcf", name: "Noa", detail: "" }] }))
            compare(sheet.title, "sender-several:01 99 00 12 34")
            compare([root.find("senderNew"), root.find("senderSearch"), root.find("senderAdd")], [null, null, null])
            tryVerify(() => root.all(root.Overlay.overlay, "senderChoice").length === 2)
            root.all(root.Overlay.overlay, "senderChoice")[1].clicked()
            tryVerify(() => root.find("senderAdd") !== null)
            compare(root.find("senderAdd").text, "sender-open")
            root.find("senderAdd").clicked()
            compare(fakeWindow.opened, [["contact", "/b.vcf", false]])
            compare(mock.writes, [])
        }

        function test_an_act_that_broke_is_said() {
            sheet.ask({ text: "one" })
            mock.answer({})
            compare(mock.status, "sender-failed")
            compare(sheet.visible, false)
        }

        function test_a_refusal_stays_said() {
            shown({ letter: "l1" }, root.water)
            root.find("senderAdd").clicked()
            mock.thingWritten(mock.writes[0].token, JSON.stringify({ problem: "No." }))
            compare(sheet.opened, true)
            compare(sheet.problem, "No.")
            compare(fakeWindow.opened, [])
            root.find("senderAdd").clicked()
            compare(mock.writes.length, 2, "asked again")
        }

        function test_a_letter_s_sender_without_the_address() {
            shown({ letter: "l1", tie: "sioul:letter/l1" }, root.water)
            compare(root.find("senderNew"), null, "they have a card")
            compare(root.find("senderAdd").text, "sender-add:Example Water")
            root.find("senderOpen").clicked()
            compare(fakeWindow.opened, [["contact", "/w.vcf", false]])
            compare(mock.writes, [])
        }

        function test_a_letter_s_name_on_two_cards_without_the_address() {
            const two = [{ key: "/w.vcf", name: "Example Water", detail: "" }, { key: "/x.vcf", name: "example water", detail: "" }]
            shown({ letter: "l1" }, Object.assign({}, root.water, { value: "", key: "", card: "", same: true, near: two, holders: two }))
            verify(sheet.title.indexOf("sender-same") === 0, sheet.title)
            verify(root.find("senderNew") !== null, "neither may be theirs")
            root.find("senderChoice").clicked()
            root.find("senderAdd").clicked()
            compare(fakeWindow.opened, [["contact", "/w.vcf", false]])
            compare(mock.writes, [])
        }

        function test_no_address_read_is_said() {
            shown({ letter: "l1" }, Object.assign({}, root.water, { value: "", key: "", card: "", near: [], fill: { name: "Example Water" } }))
            compare(root.find("senderNothing").text, "sender-no-address")
            compare(root.find("senderSearch"), null, "nothing to add to a card")
            root.find("senderNew").clicked()
            compare(fakeWindow.started, [{ kind: "contact", fill: { name: "Example Water" } }])
        }

        function test_an_address_nothing_proves_is_said() {
            shown({ email: "ana@example.org", name: "Ana", unproven: true }, { field: "emails", value: "ana@example.org", name: "Ana", key: "", card: "", whole: false, near: [], fill: {} })
            verify(root.find("senderUnproven") !== null)
        }

        function test_only_the_last_asked_is_shown() {
            sheet.ask({ text: "one" })
            const first = mock.acts[0].token
            sheet.ask({ text: "two" })
            mock.actedOff(first, JSON.stringify(Object.assign({}, root.unknown, { key: "/one.vcf", whole: true })))
            compare(fakeWindow.opened, [])
            mock.answer({ problem: "gone" })
            compare(mock.status, "gone")
            compare(sheet.visible, false)
        }
    }
}
