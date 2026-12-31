// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Letters ▸ ⚙ ▸ « Your own envelopes » (EnvelopesSettings.qml): one added with its window's
// four numbers, changed, refused with why, and removed.
// Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 420
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var list: []
        property var asked: []

        function text(key) { return key }
        function letterEnvelopes(json) {
            const asked = JSON.parse(json)
            mock.asked = mock.asked.concat([asked])
            let problem = ""
            if (asked.verb === "keep" && asked.envelope.name === "")
                problem = "no name"
            else if (asked.verb === "keep")
                mock.list = mock.list.filter(e => e.id !== asked.id).concat([Object.assign({ id: "kraft", line: asked.envelope.name + ": seen" }, asked.envelope)])
            else if (asked.verb === "remove")
                mock.list = mock.list.filter(e => e.id !== asked.id)
            return JSON.stringify({ list: mock.list, file: "", problem: problem })
        }
    }

    EnvelopesSettings {
        id: block

        width: 400
        sioul: mock
        theme: testTheme
        about: "What it is"
    }

    TestCase {
        name: "Envelopes"
        when: windowShown

        function find(name) {
            return findChild(block, name)
        }
        function press(name) {
            const item = find(name)
            verify(item && item.visible, name)
            waitForRendering(root, 200)
            mouseClick(item)
        }

        function test_an_envelope_is_measured_changed_and_removed() {
            verify(!find("ownEnvelopeName").visible)
            press("ownEnvelopeAdd")
            press("ownEnvelopeSave")
            compare(block.problem, "no name")
            verify(find("ownEnvelopeProblem").visible && find("ownEnvelopeName").visible)
            find("ownEnvelopeName").text = "Kraft"
            // As a person types them: each kept in the form when it is left.
            const numbers = { left: 20, right: 110, top: 48, bottom: 90 }
            for (const side in numbers) {
                const box = find("ownEnvelope-" + side)
                box.contentItem.text = ""
                box.contentItem.forceActiveFocus()
                for (const digit of String(numbers[side]))
                    keyClick(digit)
                keyClick(Qt.Key_Return)
                compare(block.form[side], numbers[side])
            }
            press("ownEnvelopeSheet")
            compare(JSON.stringify(mock.asked[mock.asked.length - 1]), JSON.stringify({ verb: "sheet", paper: "a4", folded: 3 }))
            press("ownEnvelopeSave")
            compare(JSON.stringify(mock.asked[mock.asked.length - 1]), JSON.stringify({ verb: "keep", id: "", envelope: { name: "Kraft", paper: "a4", folded: 3, left: 20, top: 48, right: 110, bottom: 90 } }))
            verify(block.form === null && block.problem === "")
            tryVerify(() => find("ownEnvelope:kraft") !== null)
            // Changed under its id, its numbers shown again.
            press("ownEnvelope:kraft")
            compare(find("ownEnvelope-bottom").value, 90)
            press("ownEnvelopeRemove")
            compare(JSON.stringify(mock.asked[mock.asked.length - 1]), JSON.stringify({ verb: "remove", id: "kraft" }))
            verify(block.form === null && block.list.length === 0)
        }
    }
}
