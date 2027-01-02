// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The form « Name and signature » (SignatureForm.qml): what it opens with, a picture chosen
// that waits in the form until Save, a link that leads nowhere said, Save refused kept open,
// and nothing past the edge of a phone's 360 points. Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 360
    height: 700

    readonly property string pixel: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property var calls: []

        signal signatureAnswered(int ticket, string answer)

        function text(key) { return key }
        function textWith(key, name, value) { return key }
        function textArgs(key, args) { return key }
        function viewFlag(name) { return false }
        function signatureCall(action, args) {
            mock.calls = mock.calls.concat([{ action: action, args: args }])
            return mock.calls.length
        }
        function signaturePreview(form) {
            const held = JSON.parse(form)
            return JSON.stringify({ html: held.signature + (held.photo !== "" ? "[photo]" : ""), problem: held.links.some(l => l.address === "bad") ? "BAD LINK" : "" })
        }
        function answer(value) { mock.signatureAnswered(mock.calls.length, JSON.stringify(value)) }
    }

    SignatureForm {
        id: form

        sioul: mock
        theme: testTheme
        room: root.width
    }

    TestCase {
        name: "SignatureForm"
        when: windowShown

        function init() {
            mock.calls = []
            mock.status = ""
            form.edit({ id: "work", name: "Jane", signature: "Jane Doe" })
            tryCompare(form, "opened", true)
        }

        function cleanup() {
            form.close()
            tryCompare(form, "visible", false)
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            mock.answer({ id: "work", photo: "", logo: "", links: [{ label: "Site", address: "https://example.org" }, { label: "Shop", address: "https://example.net" }], in_replies: true })
            compare(FormWalk.typingLost(this, 6, () => [form.contentItem]), [])
        }

        function test_it_opens_with_what_is_kept() {
            compare(mock.calls[0].action, "form")
            verify(!form.footer.mainEnabled, "nothing saved before it is read")
            mock.answer({ id: "work", photo: root.pixel, logo: "0123456789abcdef.png", links: [{ label: "Site", address: "https://example.org" }], in_replies: true })
            verify(form.footer.mainEnabled)
            const held = JSON.parse(form.held())
            compare(held.name, "Jane")
            compare(held.signature, "Jane Doe")
            compare(held.photo, root.pixel)
            compare(held.logo, "0123456789abcdef.png", "one not arrived here yet stays named")
            compare(held.links, [{ label: "Site", address: "https://example.org" }])
            compare(held.in_replies, true)
            verify(findChild(form.contentItem, "signatureMore").open, "unfolded, for something is set")
            verify(findChild(form.contentItem, "signatureInReplies").visible)
            // Nothing past the edge.
            verify(form.width <= root.width)
            const scroll = form.contentItem
            wait(50)
            for (const name of ["signatureChoose-photo", "signatureRemove-photo", "signatureLinkAddress-0", "signatureAddLink", "signaturePreview"]) {
                const item = findChild(scroll, name)
                verify(item !== null, name)
                verify(item.mapToItem(scroll, item.width, 0).x <= scroll.width + 1, name + " within the form")
            }
        }

        // Formatted by its bar; Ctrl+Enter saves the form, and adds no line.
        function test_the_words_are_formatted() {
            mock.answer({ id: "work", photo: "", logo: "", links: [], in_replies: false })
            const words = findChild(form.contentItem, "signatureWords")
            verify(findChild(form.contentItem, "markdownBar").visible)
            words.forceActiveFocus()
            words.select(0, 4)
            keyClick(Qt.Key_B, Qt.ControlModifier)
            compare(JSON.parse(form.held()).signature, "**Jane** Doe")
            const asked = mock.calls.length
            keyClick(Qt.Key_Return, Qt.ControlModifier)
            compare(mock.calls.length, asked + 1)
            compare([mock.calls[asked].action, JSON.parse(mock.calls[asked].args).signature], ["save", "**Jane** Doe"])
        }

        function test_a_picture_chosen_waits_for_save() {
            mock.answer({ id: "work", photo: "", logo: "", links: [], in_replies: false })
            verify(!findChild(form.contentItem, "signatureMore").open, "folded until one is set")
            form.take("photo", "file:///tmp/me.jpg")
            compare(mock.calls[1], { action: "photo", args: "file:///tmp/me.jpg" })
            verify(!form.footer.mainEnabled)
            mock.answer({ problem: "NOT A PICTURE" })
            compare(form.footer.problem, "NOT A PICTURE")
            compare(form.photo, "")
            form.take("photo", "file:///tmp/me.png")
            mock.answer({ picture: root.pixel })
            compare(form.photo, root.pixel)
            compare(form.footer.problem, "")
            verify(form.drawn.html.includes("[photo]"))
            compare(mock.calls.filter(c => c.action === "save").length, 0)
            form.footer.accepted()
            compare(mock.calls[mock.calls.length - 1].action, "save")
            mock.answer({ problem: "NO ROOM" })
            verify(form.visible, "a save refused keeps the form")
            compare(form.footer.problem, "NO ROOM")
            form.footer.accepted()
            mock.answer({ line: "SAVED" })
            compare(mock.status, "SAVED")
            tryCompare(form, "visible", false)
        }

        function test_settings_that_do_not_read_are_never_written_over() {
            mock.answer({ problem: "NOT READ" })
            verify(!form.footer.mainEnabled)
            compare(form.footer.problem, "NOT READ")
        }

        // What another device wrote since the page was drawn is shown, and what was typed meanwhile
        // stays; Save says what the form opened with.
        function test_save_says_what_the_form_opened_with() {
            const name = findChild(form.contentItem, "signatureName")
            name.forceActiveFocus()
            keyClick(Qt.Key_End)
            keyClick("t")
            const opened = { id: "work", name: "Jane", signature: "Jane Doe\nArchitect", photo: "", logo: "", links: [], in_replies: false }
            mock.answer(opened)
            compare([name.text, findChild(form.contentItem, "signatureWords").text], ["Janet", "Jane Doe\nArchitect"])
            form.footer.accepted()
            const sent = JSON.parse(mock.calls[mock.calls.length - 1].args)
            compare([sent.name, sent.signature, sent.opened], ["Janet", "Jane Doe\nArchitect", opened])
        }

        function test_a_link_that_leads_nowhere_is_said() {
            mock.answer({ id: "work", photo: "", logo: "", links: [{ label: "", address: "bad" }], in_replies: false })
            compare(form.footer.problem, "BAD LINK")
        }
    }
}
