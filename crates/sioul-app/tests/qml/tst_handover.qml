// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Hand over… » (HandOver.qml; docs/projects.md, "Handing a project over"), on a stand-in for
// Sioul: whom it is for and what is asked first, the rest folded; the helper the project
// remembers filled; the ticks go to Rust as they stand; by mail opens the draft, a PDF the letter;
// without an address the main action is the PDF; what goes wrong keeps the card open. Fiction only.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property var asked: []
        property var to: null
        property string problem: ""

        function text(id) {
            return ({ "dossier-ask-1": "Can we do it together, side by side?", "dossier-ask-4": "Can you make the call for me?" })[id] || id
        }
        function textWith(id, key, value) {
            return id + " " + value
        }
        function handOver(json) {
            const asked = JSON.parse(json)
            mock.asked = mock.asked.concat([asked])
            if (asked.verb === "read")
                return JSON.stringify({
                    title: "The roof",
                    to: mock.to,
                    contacts: [{ uri: "sioul:contact/alex", label: "Alex Martin", mail: "alex@example.org" }, { uri: "sioul:contact/noor", label: "Noor Diallo", mail: "" }],
                    parts: [{ id: "outcome", name: "When it is done", on: true }, { id: "steps", name: "The steps", on: true }],
                    hide: false,
                    steps: [{ uid: "t1", words: "Call the insurer about the photos of the roof and the two quotes · A call" }, { uid: "t2", words: "Write to the roofer" }],
                    papers: [{ uri: "sioul:paper/quote", words: "The roofer's quote · Paper" }]
                })
            if (asked.verb === "text")
                return JSON.stringify({ text: "The roof\n\nFor Alex\n\nWhat I ask\n" + asked.ask })
            return JSON.stringify(mock.problem !== "" ? { problem: mock.problem } : { letter: "l1", draft: asked.mail ? "d1" : "", said: "made", problem: "" })
        }
    }

    QtObject {
        id: shell

        property bool compact: true
        property var opened: []

        function openDraft(id) {
            shell.opened = shell.opened.concat(["draft " + id])
        }
        function openLetter(id) {
            shell.opened = shell.opened.concat(["letter " + id])
        }
    }

    Component {
        id: component

        HandOver {
            sioul: mock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        name: "HandOver"
        when: windowShown

        function init() {
            mock.asked = []
            mock.to = null
            mock.problem = ""
            mock.status = ""
            shell.opened = []
        }

        function named(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const inside = (item.contentItem ? [item.contentItem] : []).concat(Array.from(item.children || []))
            for (const child of inside) {
                const found = named(child, name)
                if (found)
                    return found
            }
            return null
        }

        function opened() {
            const hand = createTemporaryObject(component, root)
            hand.begin("roof")
            tryVerify(() => hand.opened, 2000)
            return hand
        }

        function part(hand, name) {
            return named(hand.contentItem, name) || named(hand.footer, name)
        }

        // Two things to say, the rest folded, inside a phone's width; nobody chosen, nothing to make.
        function test_two_fields_first_on_a_phone() {
            const hand = opened()
            compare(part(hand, "handTo").text, "")
            compare(part(hand, "handAsk").editText, "Can we do it together, side by side?")
            for (const fold of ["handStepsFold", "handPartsFold", "handPapersFold", "handPageFold"])
                verify(!part(hand, fold).open, fold)
            verify(!part(hand, "handMail").enabled)
            verify(hand.width <= root.width && hand.x >= 0, "inside the phone")
            verify(hand.contentItem.contentWidth <= hand.contentItem.width)
            hand.close()
        }

        // The project remembers whom: menu, card, By mail.
        function test_the_remembered_helper_is_one_press_away() {
            mock.to = { uri: "sioul:contact/alex", label: "Alex Martin", mail: "alex@example.org" }
            const hand = opened()
            compare(part(hand, "handTo").text, "Alex Martin")
            verify(part(hand, "handMail").enabled)
            mouseClick(part(hand, "handMail"))
            const asked = mock.asked[mock.asked.length - 1]
            compare([asked.verb, asked.mail, asked.to, asked.parts], ["make", true, "sioul:contact/alex", "outcome+steps"])
            compare(asked.ask, "Can we do it together, side by side?")
            compare([asked.handed, asked.going], [[], []], "nothing ticked by itself")
            compare(shell.opened, ["draft d1"])
            tryVerify(() => !hand.opened, 2000)
        }

        // Another project after a name was taken: its own helper is shown, and is the one written to; none, none.
        function test_the_name_shown_is_whom_it_goes_to() {
            const hand = opened()
            const to = part(hand, "handTo")
            to.forceActiveFocus()
            for (const c of "ale")
                keyClick(c)
            keyClick(Qt.Key_Return)
            compare(hand.helper.uri, "sioul:contact/alex")
            hand.close()
            tryVerify(() => !hand.opened, 2000)
            mock.to = { uri: "sioul:contact/noor", label: "Noor Diallo", mail: "" }
            hand.begin("cellar")
            tryVerify(() => hand.opened, 2000)
            compare([to.text, hand.helper.uri, hand.asked("make").to], ["Noor Diallo", "sioul:contact/noor", "sioul:contact/noor"])
            hand.close()
            tryVerify(() => !hand.opened, 2000)
            mock.to = null
            hand.begin("attic")
            tryVerify(() => hand.opened, 2000)
            compare([to.text, hand.helper], ["", null])
            hand.close()
        }

        // Typed and taken from the contacts; the ticks go as they stand; the page read as it is.
        function test_the_ticks_go_with_the_page() {
            const hand = opened()
            const to = part(hand, "handTo")
            to.forceActiveFocus()
            for (const c of "ale")
                keyClick(c)
            compare(hand.helper, null)
            keyClick(Qt.Key_Return)
            compare(to.text, "Alex Martin")
            compare(hand.helper.uri, "sioul:contact/alex")
            part(hand, "handStepsFold").open = true
            const step = part(hand, "handStep")
            verify(step !== null)
            tryVerify(() => step.width <= hand.contentItem.width && step.contentItem.lineCount > 1, 2000, "a long step wraps")
            step.toggle()
            step.toggled()
            part(hand, "handPapersFold").open = true
            part(hand, "handPaper").toggle()
            part(hand, "handPaper").toggled()
            part(hand, "handPartsFold").open = true
            part(hand, "handPart_outcome").toggle()
            part(hand, "handPart_outcome").toggled()
            verify(!part(hand, "handPart_steps").enabled, "the last part stays")
            part(hand, "handHide").toggle()
            part(hand, "handHide").toggled()
            part(hand, "handPageFold").open = true
            verify(part(hand, "handPage").text.indexOf("Can we do it together") > 0)
            part(hand, "handPdf").clicked()
            const asked = mock.asked[mock.asked.length - 1]
            compare([asked.mail, asked.parts, asked.handed, asked.going], [false, "steps+hide-numbers", ["t1"], ["sioul:paper/quote"]])
            compare(shell.opened, ["letter l1"])
            compare(mock.status, "made")
        }

        // No address: the PDF is the main action. What goes wrong is said and the card stays.
        function test_without_an_address_and_when_it_fails() {
            mock.to = { uri: "sioul:contact/noor", label: "Noor Diallo", mail: "" }
            mock.problem = "no letters"
            const hand = opened()
            compare(part(hand, "handMail").text, "hand-pdf")
            compare(part(hand, "handToLine").text, "hand-mail-none")
            part(hand, "handMail").clicked()
            compare(mock.asked[mock.asked.length - 1].mail, false)
            compare(hand.problem, "no letters")
            verify(hand.opened)
            compare(shell.opened, [])
            hand.close()
        }
    }
}
