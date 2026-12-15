// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A forged message's banner in the Reader (ForgedBanner.qml), and the
// first-time question for usurped mail's folder (UsurpedFolder.qml), on a
// stand-in for Sioul: nothing shows for other mail; its words are shown as
// written; "Block" asks the Reader, and is the banner's one button (the
// words of 15 December 2026: legitimate, usurped or spam is the card's one control); no
// Block for a message whose own domain disowns it; the question offers the
// account's folders and a name to make, and asks Rust for the one chosen,
// with the message to move; inside a phone's 412 points. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 732

    Theme {
        id: testTheme

        touch: true
    }

    QtObject {
        id: mock

        // What the banner asked of Rust, in order.
        property var asked: []

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function forgedFolder(account, name, create, key) {
            mock.asked = mock.asked.concat([[account, name, create, key]])
        }
    }

    function borrowed() {
        return {
            title: "This message is not from <b>Exemple</b>.",
            text: "Its subject says it comes from Exemple, but it comes from web.example. Exemple writes from exemple.example. Sioul set it aside; nothing was deleted.",
            claims: "Exemple",
            block: "@web.example"
        }
    }

    // A message's state with no folder chosen yet (`view::StandingView`).
    readonly property var unfiled: ({ now: "usurped", by: "sioul", acts: { legitimate: "genuine", usurped: "forged", spam: "spam" }, note: "", account: "home", folder: "",
                                     choices: [["INBOX.Club", "Club"], ["INBOX.Usurpations", "Usurpations"]], suggested: "Usurpations" })

    Component {
        id: shown

        ForgedBanner {
            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: asking

        UsurpedFolder {
            width: root.width
            sioul: mock
            theme: testTheme
            messageKey: "/stand-in/mail/home/cur/1"
        }
    }

    TestCase {
        name: "ForgedBanner"
        when: windowShown

        function init() {
            mock.asked = []
        }

        function open(forged) {
            const banner = createTemporaryObject(shown, root, { forged: forged })
            verify(banner)
            return banner
        }

        function named(item, wanted) {
            if (item.objectName === wanted)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; i++) {
                const hit = named(kids[i], wanted)
                if (hit)
                    return hit
            }
            return null
        }

        function test_nothing_shows_for_other_mail() {
            const banner = open(null)
            verify(!banner.visible)
        }

        function test_its_words_as_written_and_its_one_button() {
            const banner = open(root.borrowed())
            verify(banner.visible)
            waitForRendering(banner)
            const title = named(banner, "forgedTitle")
            compare(title.text, "This message is not from <b>Exemple</b>.")
            compare(title.textFormat, Text.PlainText, "a name from a message is never markup")
            compare(named(banner, "forgedText").textFormat, Text.PlainText)
            let blocked = 0
            banner.blocked.connect(() => blocked++)
            mouseClick(named(banner, "forgedBlock"))
            compare(blocked, 1)
            verify(named(banner, "forgedBlock").text.indexOf("@web.example") >= 0, "Block names the domain")
            for (const gone of ["forgedGenuine", "forgedMove", "forgedChoose", "forgedQuestion"])
                compare(named(banner, gone), null, gone + ": the card's control does it")
            verify(banner.width <= root.width, "within a phone's edge")
        }

        function test_no_block_when_its_domain_disowns_it() {
            const disowned = root.borrowed()
            disowned.claims = ""
            disowned.block = ""
            const banner = open(disowned)
            verify(!named(banner, "forgedBlock").visible, "the address was forged: blocking it would block its owner")
        }

        function test_the_first_time_question() {
            const question = createTemporaryObject(asking, root, { standing: root.unfiled })
            verify(question)
            waitForRendering(question)
            compare(named(question, "usurpedExisting").count, 2, "the account's own folders")
            compare(named(question, "usurpedTyped").text, "Usurpations", "the name offered")
            mouseClick(named(question, "usurpedCreate"))
            compare(mock.asked, [["home", "Usurpations", true, "/stand-in/mail/home/cur/1"]], "made under the name typed, the message moved once it is")
            named(question, "usurpedExisting").currentIndex = 0
            mouseClick(named(question, "usurpedUse"))
            compare(mock.asked[1], ["home", "INBOX.Club", false, "/stand-in/mail/home/cur/1"], "an existing one, by its server name")
            named(question, "usurpedTyped").text = "  "
            verify(!named(question, "usurpedCreate").enabled, "no folder without a name")
            let cancelled = 0
            question.cancelled.connect(() => cancelled++)
            mouseClick(named(question, "usurpedCancel"))
            compare(cancelled, 1)
            verify(question.width <= root.width && named(question, "usurpedCreate").x + named(question, "usurpedCreate").width <= root.width, "within a phone's edge")
        }
    }
}
