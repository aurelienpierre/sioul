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
        property var pictured: []
        property bool pictureHeld: false
        signal draftWritten(string id, string what, string line, bool problem)
        property string kind: "reply"
        property string clipboard: ""
        property string quote: "Jane wrote:\n\n> Hello\n"

        function draft(id) {
            if (id === "d2")
                return JSON.stringify({
                    id: "d2", account: "work", kind: mock.kind, title: "", below: "BELOW", then: "THEN", in_text: "IN", attached: "WITH", original_goes: "below", original_moves: true, signature_below: true, sign: false, encrypt: false, to: "", cc: "", bcc: "", subject: "", attachments: [], forwarded: [], attaching: "",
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
        // « In writing »'s stand-in (`writtenkit::call`): a sheet, one sentence, whose words wait for a date.
        property var writtenAsked: []
        property bool writtenFirst: false
        function writtenKit(json) {
            const asked = JSON.parse(json)
            if (asked.verb !== "read")
                mock.writtenAsked.push(asked)
            if (asked.verb === "phrase")
                return JSON.stringify({ text: "See you on … then.", said: "to fill: the date", problem: "" })
            if (asked.verb === "sheet")
                return JSON.stringify({ file: "/stand-in/My sheet.pdf", problem: "" })
            return JSON.stringify({ notes: true, set: true, sheet: { path: "W/Sheet.md", there: true, uri: "sioul:note/W/Sheet.md" }, phrases: { path: "W/S", there: true, count: 1 }, list: [{ path: "W/S/A & B.md", name: "A & B" }], folder: "W", first: mock.writtenFirst, said: "", problem: "" })
        }
        property var attachedUrls: []
        function attach(id, url) { mock.attachedUrls = mock.attachedUrls.concat([[id, url]]) }
        function saveDraft(edit) {
            mock.saved += 1
            mock.lastEdit = JSON.parse(edit)
            return ""
        }
        property var sent: []
        function send(id) {
            mock.sent = mock.sent.concat([id])
            return "NOT SENT"
        }
        function signatureBelow(id, account) {
            mock.drawn = mock.drawn.concat([[id, account]])
            return "<p>Jane Doe</p>"
        }
        function textPicture(id, url) {
            if (url === "" && !mock.pictureHeld)
                return false
            mock.pictured = mock.pictured.concat([[id, url]])
            return true
        }
        function quoteBelow(id) { return "<blockquote>Jane</blockquote>" }
        function quoteInText(id) { return mock.quote }
        function pastedMarkdown() { return mock.clipboard }
        function mailPreview(id, markdown) { return "<p>" + markdown + "</p>" }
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

        function autosaved() {
            wait(900)
        }

        // The bar formats what is selected in the mail, and what is sent holds the marks; Ctrl+Enter still sends.
        function test_the_bar_formats_the_mail() {
            const body = find(compose, "composeBody")
            const bar = find(compose, "markdownBar")
            verify(body && bar && bar.visible)
            const before = body.written()
            below.front = false
            below.visible = false
            body.show("Hello Jane")
            body.forceActiveFocus()
            body.select(6, 10)
            body.act("bold")
            compare([body.written(), body.selectedText], ["Hello **Jane**", "Jane"])
            compare(compose.words(), "Hello **Jane**")
            // A press while the keyboard is in another field: kept, and typing goes on in the text.
            autosaved()
            find(compose, "composeSubject").forceActiveFocus()
            body.select(0, 5)
            mock.saved = 0
            mouseClick(find(bar, "markdown-italic"))
            compare(body.written(), "*Hello* **Jane**")
            verify(body.activeFocus)
            tryVerify(() => mock.saved === 1, 2000, "saved by itself")
            body.show("Hello **Jane**")
            compose.previewing = true
            verify(!bar.visible, "read: nothing to format")
            compose.previewing = false
            verify(bar.visible)
            body.forceActiveFocus()
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare([mock.sent, mock.lastEdit.body], [["d1"], "Hello **Jane**"])
            compare(body.written(), "Hello **Jane**", "no line added")
            below.front = true
            below.visible = true
            body.show(before)
        }

        // A text said changed though it is the same (its lines' spacing set): nothing saved.
        function test_nothing_typed_is_nothing_saved() {
            const body = find(compose, "composeBody")
            autosaved()
            mock.saved = 0
            body.textChanged()
            autosaved()
            compare(mock.saved, 0)
            body.insert(0, "A")
            tryVerify(() => mock.saved === 1, 2000)
            body.remove(0, 1)
            tryVerify(() => mock.saved === 2, 2000, "taken away again: saved too")
        }

        // Signed or encrypted with S/MIME, it is said under the boxes, and only when one is ticked.
        function test_a_message_that_goes_with_smime_says_so() {
            const line = find(compose, "withSmime")
            verify(line && !line.visible)
            const read = smime => mock.draftWritten("d1", "protection", JSON.stringify({ can_sign: true, can_encrypt: true, missing: [], smime: smime }), false)
            read("Protected with S/MIME.")
            verify(!line.visible)
            const kept = compose.draft
            compose.draft = Object.assign({}, kept, { sign: true })
            tryVerify(() => line.visible)
            compare(line.text, "Protected with S/MIME.")
            read("")
            tryVerify(() => !line.visible)
            compose.draft = kept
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

        // « Sentence ▾ »: the one chosen goes where the cursor is, filled for this mail, its gap
        // selected; the sheet attached as a PDF, offered first to someone not known yet.
        function test_a_ready_sentence_and_the_sheet() {
            const button = find(below, "phraseButton")
            const body = find(below, "composeBody")
            verify(button.visible)
            const saved = mock.saved
            body.text = "Hello. Bye."
            body.cursorPosition = 7
            mouseClick(button)
            verify(mock.saved > saved, "the draft written first, whom it is for with it")
            tryVerify(() => button.choices.opened)
            compare(button.choices.itemAt(0).text, "A && B")
            button.choices.itemAt(0).triggered()
            compare(mock.writtenAsked.length, 1)
            compare([mock.writtenAsked[0].path, mock.writtenAsked[0].draft], ["W/S/A & B.md", "d2"])
            compare(body.text, "Hello. See you on … then.Bye.")
            compare(body.selectedText, "…", "what waits for a word is selected")
            compare(below.said, "to fill: the date")
            button.choices.close()
            verify(button.sheet && !button.first)
            mock.writtenFirst = true
            button.read(null)
            verify(button.first)
            mock.writtenFirst = false
            button.read(null)
            below.attachSheet()
            compare(mock.attachedUrls, [["d2", "file:///stand-in/My%20sheet.pdf"]])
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

        // The entries of a menu that show, by their names.
        function entries(menu) {
            const shown = []
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i).height > 0)
                    shown.push(menu.itemAt(i).objectName)
            return shown
        }

        function test_the_message_answered_goes_elsewhere() {
            const body = find(below, "composeBody")
            const line = find(below, "composeOriginal")
            const said = find(below, "composeBelow")
            const menu = Array.from(line.data).find(d => d.objectName === "composeOriginalMenu")
            body.text = "Hello."
            below.setSignature(true)
            verify(line.visible)
            menu.popup(line, 0, 0)
            tryVerify(() => menu.opened)
            compare(entries(menu), ["composeOriginalInText"], "a reply is never one attached file")
            menu.close()
            // Too long to be typed: said, nothing changed.
            mock.quote = ""
            below.quoteInText()
            compare(body.text, "Hello.")
            compare(JSON.parse(below.edit()).original_goes, "below")
            mock.quote = "Jane wrote:\n\n> Hello\n"
            // Typed at the end, one step of undo, and no longer below.
            body.cursorPosition = 3
            below.quoteInText()
            compare(body.text, "Hello.\n\nJane wrote:\n\n> Hello\n")
            compare(body.cursorPosition, 3)
            compare(said.text, "IN")
            compare(JSON.parse(below.edit()).original_goes, "in-text")
            body.undo()
            compare(body.text, "Hello.")
            menu.popup(line, 0, 0)
            tryVerify(() => menu.opened)
            compare(entries(menu), ["composeOriginalBelow"])
            menu.close()
            below.setOriginal("attached")
            compare(said.text, "WITH")
            below.setOriginal("below")
            compare(said.text, "THEN")
        }

        function test_a_picture_goes_in_the_text() {
            const body = find(compose, "composeBody")
            const before = body.text
            body.forceActiveFocus()
            tryVerify(() => body.activeFocus)
            body.text = "ab"
            body.cursorPosition = 1
            mock.pictureHeld = true
            keyClick(Qt.Key_V, Qt.ControlModifier)
            mock.pictureHeld = false
            compare(mock.pictured, [["d1", ""]])
            compare(body.text, "ab", "nothing before it is kept")
            mock.draftWritten("d1", "pictured", "![picture](d1-0123456789abcdef.png)", false)
            compare(body.text, "a![picture](d1-0123456789abcdef.png)b")
            compare(body.selectedText, "picture", "its words, to be written over")
            // One that cannot be read: said, the text as it was.
            mock.draftWritten("d1", "pictured", "unread", true)
            compare(body.text, "a![picture](d1-0123456789abcdef.png)b")
            compare(compose.note, "unread")
            body.text = before
        }

        function test_formatted_text_is_pasted_as_markdown() {
            const body = find(compose, "composeBody")
            const before = body.text
            body.forceActiveFocus()
            tryVerify(() => body.activeFocus)
            // What the clipboard says plain: "Hello", by the field's own copy.
            body.text = "Hello"
            body.selectAll()
            body.copy()
            body.text = "ab"
            mock.clipboard = "**Hello**"
            body.cursorPosition = 1
            keyClick(Qt.Key_V, Qt.ControlModifier)
            compare(body.text, "a**Hello**b")
            compare(body.cursorPosition, 10, "after what was pasted")
            body.undo()
            compare(body.text, "ab", "one step")
            // Over a selection.
            body.select(0, 2)
            keyClick(Qt.Key_V, Qt.ControlModifier)
            compare(body.text, "**Hello**")
            // Its plain words, asked, or when they say as much.
            body.text = ""
            keyClick(Qt.Key_V, Qt.ControlModifier | Qt.ShiftModifier)
            compare(body.text, "Hello")
            mock.clipboard = ""
            body.text = ""
            keyClick(Qt.Key_V, Qt.ControlModifier)
            compare(body.text, "Hello")
            body.text = before
        }
    }
}
