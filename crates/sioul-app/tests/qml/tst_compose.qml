// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The writing window's « From » (Compose.qml): another address chosen, its
// signature takes the old one's place below the text, even when the text holds its words; only
// the end of the text changes, so the words typed before it, the cursor and the field's undo stay.
// And the signature drawn below the text: its line, its menu, its preview, and « From » which leaves the text alone.
// Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 700

    Theme {
        id: testTheme
    }

    // The backend as Compose asks it: the draft, the words, and the signature's swap
    // (`compose::Draft::signature_swapped`, its rule written out here).
    QtObject {
        id: mock

        property var swaps: []
        property int saved: 0
        property var lastEdit: null
        property var drawn: []

        function draft(id) {
            if (id === "d2")
                return JSON.stringify({
                    id: "d2", account: "work", kind: "reply", title: "", below: "BELOW", then: "THEN", signature_below: true, sign: false, encrypt: false, to: "", cc: "", bcc: "", subject: "", attachments: [], forwarded: [], attaching: "",
                    accounts: [{ id: "work", label: "work@example.org", signature: "Jane Doe", has_signature: true, signature_missing: true }, { id: "home", label: "home@example.org", signature: "", has_signature: false, signature_missing: false }],
                    body: "Hello.",
                    protection: { can_sign: false, can_encrypt: false, missing: [] }
                })
            return JSON.stringify({
                id: "d1", account: "work", kind: "new", title: "", below: "", sign: false, encrypt: false, to: "", cc: "", bcc: "", subject: "", attachments: [], forwarded: [], attaching: "",
                accounts: [{ id: "work", label: "work@example.org", signature: "Jane Doe\nArchitect" }, { id: "home", label: "home@example.org", signature: "Jane" }],
                body: "Hello, Jane here.\n\n-- \nJane Doe\nArchitect",
                protection: { can_sign: false, can_encrypt: false, missing: [] }
            })
        }
        function text(key) { return key }
        // A view's flag kept (`passwords-shown`): none here.
        function viewFlag(name) { return false }
        function textArgs(key, args) { return key }
        function textWith(key, name, value) { return key }
        function textCounted(key, n) { return key }
        function saveDraft(edit) {
            mock.saved += 1
            mock.lastEdit = JSON.parse(edit)
            return ""
        }
        function signatureBelow(id, account) {
            mock.drawn = mock.drawn.concat([[id, account]])
            return "<p>Jane Doe</p>"
        }
        function mailPreview(markdown) { return "<p>" + markdown + "</p>" }
        function signatureSwapped(body, before, after) {
            mock.swaps = mock.swaps.concat([[before, after]])
            const line = "\n\n-- \n"
            const kept = before !== "" && body.endsWith(line + before) ? body.slice(0, body.length - (line + before).length) : body
            return after !== "" ? kept + line + after : kept
        }
    }

    Compose {
        id: compose

        sioul: mock
        theme: testTheme
        draftId: "d1"
        width: 800
        height: 600
    }

    Compose {
        id: below

        y: 0
        sioul: mock
        theme: testTheme
        draftId: "d2"
        width: 360
        height: 600
    }

    TestCase {
        name: "Compose"
        when: windowShown

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found)
                    return found
            }
            return item.contentItem && item.contentItem !== item ? find(item.contentItem, name) : null
        }

        function test_from_swaps_the_signature_and_keeps_what_was_typed() {
            const from = find(compose, "composeFrom")
            const body = find(compose, "composeBody")
            verify(from !== null && body !== null)
            compare(body.text, "Hello, Jane here.\n\n-- \nJane Doe\nArchitect")
            // A word typed first, the cursor after it.
            body.insert(5, "!")
            body.cursorPosition = 6
            from.currentIndex = 1
            from.activated(1)
            compare(mock.swaps, [["Jane Doe\nArchitect", "Jane"]])
            compare(body.text, "Hello!, Jane here.\n\n-- \nJane", "the home address's signature, though the text holds its words")
            compare(body.cursorPosition, 6, "the cursor where it was")
            verify(body.canUndo, "the field's undo kept")
            // Back to work: its signature again, once.
            from.currentIndex = 0
            from.activated(0)
            compare(body.text, "Hello!, Jane here.\n\n-- \nJane Doe\nArchitect")
        }

        function test_the_signature_goes_below_the_text() {
            const body = find(below, "composeBody")
            const line = find(below, "composeSignature")
            const add = find(below, "composeSignatureAdd")
            const quote = find(below, "composeBelow")
            verify(line.visible && !add.visible)
            compare(quote.text, "THEN", "the message answered comes after it")
            compare(below.edit().includes('"signature_below":true'), true)
            // The preview draws it under the text.
            below.previewing = true
            compare(mock.drawn, [["d2", "work"]], "drawn in Preview, and only then")
            below.previewing = false
            // Another address, without a signature: the text left alone, nothing said of one.
            const from = find(below, "composeFrom")
            const swaps = mock.swaps.length
            from.currentIndex = 1
            from.activated(1)
            compare(mock.swaps.length, swaps)
            compare(body.text, "Hello.")
            verify(!line.visible && !add.visible)
            compare(quote.text, "BELOW")
            from.currentIndex = 0
            from.activated(0)
            verify(line.visible)
            // None for this message, then back.
            below.setSignature(false)
            verify(!line.visible && add.visible)
            compare(JSON.parse(below.edit()).signature_below, false)
            add.activated()
            verify(line.visible && !add.visible)
            // Written in the text: typed there once, and no longer below.
            below.writeSignature()
            compare(body.text, "Hello.\n\n-- \nJane Doe")
            verify(!line.visible && !add.visible, "the text holds it")
            compare(JSON.parse(below.edit()).signature_below, false)
        }
    }
}
