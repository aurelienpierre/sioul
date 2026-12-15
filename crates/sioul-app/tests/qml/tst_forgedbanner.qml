// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A forged message's banner in the Reader (ForgedBanner.qml), on a stand-in
// for Sioul: nothing shows for other mail; its words are shown as written;
// "It is genuine" and "Block" ask the Reader; no Block for a message whose
// own domain disowns it; the first-time question offers the account's
// folders and a name to make, and asks Rust for the one chosen; once a
// folder is chosen, the question is gone and the message can be moved
// there; inside a phone's 412 points. Run by tools/qml-test.sh.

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
        function forgedFolder(account, name, create) {
            mock.asked = mock.asked.concat([[account, name, create]])
        }
    }

    function borrowed(folder) {
        return {
            title: "This message is not from <b>Exemple</b>.",
            text: "Its subject says it comes from Exemple, but it comes from web.example. Exemple writes from exemple.example. Sioul set it aside; nothing was deleted.",
            claims: "Exemple",
            block: "@web.example",
            account: "home",
            folder: folder,
            choices: [["INBOX.Club", "Club"], ["INBOX.Usurpations", "Usurpations"]],
            suggested: "Usurpations"
        }
    }

    Component {
        id: shown

        ForgedBanner {
            width: root.width
            sioul: mock
            theme: testTheme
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

        function test_its_words_as_written_and_its_buttons() {
            const banner = open(root.borrowed("INBOX.Usurpations"))
            verify(banner.visible)
            waitForRendering(banner)
            const title = named(banner, "forgedTitle")
            compare(title.text, "This message is not from <b>Exemple</b>.")
            compare(title.textFormat, Text.PlainText, "a name from a message is never markup")
            compare(named(banner, "forgedText").textFormat, Text.PlainText)
            let acted = []
            banner.acted.connect(action => acted.push(action))
            mouseClick(named(banner, "forgedGenuine"))
            mouseClick(named(banner, "forgedBlock"))
            compare(acted, ["genuine", "block"])
            verify(named(banner, "forgedBlock").text.indexOf("@web.example") >= 0, "Block names the domain")
            verify(named(banner, "forgedMove").visible, "a folder chosen: it can be moved there")
            verify(!named(banner, "forgedChoose").visible, "no question once a folder is chosen")
            verify(banner.width <= root.width, "within a phone's edge")
        }

        function test_no_block_when_its_domain_disowns_it() {
            const disowned = root.borrowed("INBOX.Usurpations")
            disowned.claims = ""
            disowned.block = ""
            const banner = open(disowned)
            verify(!named(banner, "forgedBlock").visible, "the address was forged: blocking it would block its owner")
            verify(named(banner, "forgedGenuine").visible)
        }

        function test_in_the_folder_it_is_not_moved_again() {
            const banner = open(root.borrowed("INBOX.Usurpations"))
            banner.role = "forged"
            verify(!named(banner, "forgedMove").visible)
        }

        function test_the_first_time_question() {
            const banner = open(root.borrowed(""))
            const choose = named(banner, "forgedChoose")
            verify(choose.visible, "no folder chosen yet: the question is offered")
            verify(!named(banner, "forgedQuestion").visible, "asked only when pressed")
            verify(!named(banner, "forgedMove").visible, "nowhere to move it yet")
            mouseClick(choose)
            verify(named(banner, "forgedQuestion").visible)
            compare(named(banner, "forgedExisting").count, 2, "the account's own folders")
            compare(named(banner, "forgedTyped").text, "Usurpations", "the name offered")
            mouseClick(named(banner, "forgedCreate"))
            compare(mock.asked, [["home", "Usurpations", true]], "made under the name typed")
            named(banner, "forgedExisting").currentIndex = 0
            mouseClick(named(banner, "forgedUse"))
            compare(mock.asked[1], ["home", "INBOX.Club", false], "an existing one, by its server name")
            named(banner, "forgedTyped").text = "  "
            verify(!named(banner, "forgedCreate").enabled, "no folder without a name")
        }
    }
}
