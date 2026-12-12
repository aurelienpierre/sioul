// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The letters' editor (LetterEditor.qml) on a stand-in for Sioul: a new
// letter composed from the form, its page previewed and its remarks said,
// saved when the editor closes; at a phone's width one pane at a time,
// nothing past the screen's edge, and both panes on a computer; a card
// picked writes its name and address out; a header that does not read
// keeps the text and says its line; a sent letter stays as it left; "Mark
// as sent" gives the day, the way and the tracking number. Every name and
// address is invented. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 860

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        // What the editor asked, in order.
        property var composed: []
        property var saved: []
        property var marked: []
        property int previews: 0
        property string state: "draft"

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        // A source here is "SRC|" and its form and body as JSON; "broken" does not read.
        function letterFields(source) {
            if (source === "broken")
                return JSON.stringify({ fields: null, body: "", error: "a list never closed", line: 3 })
            if (source.startsWith("SRC|")) {
                const made = JSON.parse(source.slice(4))
                return JSON.stringify({ fields: made.fields, body: made.body, error: "", line: 0 })
            }
            return JSON.stringify({ fields: {}, body: source, error: "", line: 0 })
        }
        function letterCompose(before, form, body) {
            mock.composed = mock.composed.concat([form])
            const was = before.startsWith("SRC|") ? JSON.parse(before.slice(4)).fields : {}
            return "SRC|" + JSON.stringify({ fields: Object.assign({}, was, JSON.parse(form)), body: body })
        }
        function letterPreview(source) {
            mock.previews += 1
            return JSON.stringify({ pdf: "", pages: 1, remarks: ["Fits a DL. Fits a C5."], error: "" })
        }
        function letterOpen(id) {
            const source = "SRC|" + JSON.stringify({ fields: { to_name: "Caisse des eaux du Val", to_address: "12 rue des Tilleuls\n69003 Lyon", subject: "Résiliation" }, body: "Je résilie." })
            return JSON.stringify({ id: id, source: source, state: mock.state, pdf: mock.state === "sent" ? "" : "", folder: "", written: true, error: "" })
        }
        function letterSave(id, source, folder) {
            mock.saved = mock.saved.concat([{ id: id, source: source, folder: folder }])
            return JSON.stringify({ id: id === "" ? "2026-12-12-0000abcd" : id, pdf: "", error: "" })
        }
        function letterMarkSent(id, day, how, tracking) {
            mock.marked = [id, day, how, tracking]
            mock.state = "sent"
            return ""
        }
        function letterBackToDraft(id) {
            mock.state = "draft"
            return ""
        }
        function letterRecipients(query) {
            return JSON.stringify([{ label: "Mairie de l’Exemple · 1 place de la Mairie", name: "Mairie de l’Exemple", address: "1 place de la Mairie\n69001 Lyon", contact: "sioul:contact/invented" }])
        }
        function letterUsual(format) {
            return JSON.stringify({ openings: ["Madame, Monsieur,"], closings: ["Je vous prie d’agréer mes salutations distinguées."], envelopes: [{ id: "dl", name: "DL" }, { id: "c5", name: "C5" }] })
        }
        function letterLaPoste() {
            return "https://example.org/registered"
        }
    }

    LetterEditor {
        id: editor

        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "LetterEditor"
        when: windowShown

        // Every item shown, past the right edge of the screen: its name and its right edge.
        function past(item, found) {
            if (!item || !item.visible)
                return found
            const right = item.mapToItem(root, item.width, 0).x
            if (item.width > 0 && right > root.width + 0.5)
                found.push((item.objectName || item.text || item.toString()) + " ends at " + Math.round(right))
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                past(kids[i], found)
            if (item.contentItem && item.contentItem !== item)
                past(item.contentItem, found)
            return found
        }

        // Every label shown under `item`.
        function labels(item, found) {
            if (!item || !item.visible)
                return found
            if (item instanceof Label && item.text !== "")
                found.push(item.text)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                labels(kids[i], found)
            if (item.contentItem && item.contentItem !== item)
                labels(item.contentItem, found)
            return found
        }

        function init() {
            mock.composed = []
            mock.saved = []
            mock.marked = []
            mock.previews = 0
            mock.state = "draft"
            root.width = 412
        }

        function cleanup() {
            editor.close()
            tryVerify(() => !editor.opened)
        }

        // A new letter: each field written into its source, the page previewed
        // shortly after, its remarks said; saved in its folder when it closes.
        function test_a_new_letter_is_composed_previewed_and_saved() {
            editor.newLetter({}, "Water")
            tryVerify(() => editor.opened)
            editor.setField("to_name", "Lucie Exemple")
            editor.setField("subject", "Résiliation")
            editor.setBody("Je résilie le contrat.")
            compare(editor.fields.subject, "Résiliation")
            verify(mock.composed.length >= 4, mock.composed.join(" | "))
            tryVerify(() => mock.previews >= 2, 2000, "the page rendered after the typing")
            compare(editor.remarks, ["Fits a DL. Fits a C5."])
            compare(editor.title, "letter-editor-title: Lucie Exemple")
            editor.close()
            tryVerify(() => mock.saved.length === 1)
            compare(mock.saved[0].id, "", "a new letter")
            compare(mock.saved[0].folder, "Water")
            verify(mock.saved[0].source.indexOf("Je résilie le contrat.") > 0)
            compare(editor.letterId, "2026-12-12-0000abcd")
            // Closed again without a change: nothing saved twice.
            editor.open()
            tryVerify(() => editor.opened)
            editor.close()
            tryVerify(() => !editor.opened)
            compare(mock.saved.length, 1)
        }

        // A phone: the form, or the page under its tab; nothing past 412 points.
        function test_a_phone_shows_one_pane_at_a_time() {
            editor.openLetter("l1")
            tryVerify(() => editor.opened)
            waitForRendering(editor.contentItem)
            verify(!editor.wide)
            const write = findChild(editor.contentItem, "letterWrite")
            const page = findChild(editor.contentItem, "letterPage")
            const tabs = findChild(editor.contentItem, "letterTabs")
            verify(tabs.visible && write.visible && !page.visible)
            tabs.currentIndex = 1
            tryVerify(() => page.visible && !write.visible)
            verify(labels(page, []).indexOf("Fits a DL. Fits a C5.") >= 0, labels(page, []).join(" | "))
            // The row lays its panes out again at its next polish, once the tab changed.
            tryVerify(() => past(editor.contentItem, []).length === 0, 2000, "nothing past 412 points")
            compare(past(editor.contentItem, []).join("; "), "", "nothing past 412 points")
            tabs.currentIndex = 0
            tryVerify(() => write.visible)
            tryVerify(() => past(editor.contentItem, []).length === 0, 2000, "nothing past 412 points, the form shown")
            compare(past(editor.contentItem, []).join("; "), "", "nothing past 412 points, the form shown")
            compare(past(editor.header, []).join("; "), "", "the actions wrap within 412 points")
        }

        // A computer: the letter and its page side by side.
        function test_a_computer_shows_both_panes() {
            root.width = 1280
            editor.openLetter("l1")
            tryVerify(() => editor.opened && editor.wide)
            const write = findChild(editor.contentItem, "letterWrite")
            const page = findChild(editor.contentItem, "letterPage")
            const tabs = findChild(editor.contentItem, "letterTabs")
            verify(write.visible && page.visible && !tabs.visible)
        }

        // A card picked: its name and address written out in the letter.
        function test_a_card_picked_fills_the_recipient() {
            editor.newLetter({}, "")
            tryVerify(() => editor.opened)
            editor.found = JSON.parse(mock.letterRecipients("mairie"))
            editor.pick(editor.found[0])
            compare(editor.fields.to_name, "Mairie de l’Exemple")
            compare(editor.fields.to_address, "1 place de la Mairie\n69001 Lyon")
            compare(editor.fields.to_contact, "sioul:contact/invented")
            compare(editor.found.length, 0)
        }

        // A header that does not read: the text kept, its line said, the form refused until it reads.
        function test_a_header_that_does_not_read_keeps_the_text() {
            editor.openLetter("l1")
            tryVerify(() => editor.opened)
            editor.textMode = true
            editor.setSource("broken")
            verify(!editor.showForm())
            verify(editor.textMode)
            verify(editor.problem.indexOf("letter-editor-unread: 3") === 0, editor.problem)
            editor.setSource(mock.letterCompose("", JSON.stringify({ subject: "Lu" }), "Corps"))
            verify(editor.showForm())
            compare(editor.fields.subject, "Lu")
            compare(editor.problem, "")
        }

        // Marked as sent: the day, the way and the number given; then read-only, and back to draft on demand.
        function test_marked_as_sent_it_stays_as_it_left() {
            editor.openLetter("l1")
            tryVerify(() => editor.opened)
            editor.setField("subject", "Résiliation du contrat")
            const sent = findChild(editor.header, "letterMarkSent")
            verify(sent.visible)
            sent.clicked()
            compare(mock.saved.length, 1, "saved before it is marked")
            tryVerify(() => editor.sentForm.opened)
            const form = editor.sentForm.contentItem
            findChild(form, "letterSentHow").currentIndex = 1
            findChild(form, "letterSentTracking").text = "1A23456"
            findChild(form, "letterSentDay").text = "2026-12-14"
            findChild(form, "letterSentConfirm").clicked()
            compare(mock.marked, ["l1", "2026-12-14", "registered", "1A23456"])
            tryVerify(() => editor.frozen)
            verify(!findChild(editor.header, "letterMarkSent").visible && findChild(editor.header, "letterBackToDraft").visible)
            // Frozen: a change writes nothing, closing saves nothing.
            const before = mock.composed.length
            editor.setField("subject", "Autre")
            compare(mock.composed.length, before)
            // Written again from the sent one: a new draft, the same subject and body, no id.
            editor.copyLetter()
            compare(editor.letterId, "")
            verify(!editor.frozen && editor.dirty)
            compare(editor.fields.to_name, "Caisse des eaux du Val")
            compare(editor.body, "Je résilie.")
            editor.close()
            tryVerify(() => mock.saved.length === 2 && mock.saved[1].id === "")
        }

        function test_back_to_draft() {
            mock.state = "sent"
            editor.openLetter("l1")
            tryVerify(() => editor.opened && editor.frozen)
            findChild(editor.header, "letterBackToDraft").clicked()
            tryVerify(() => !editor.frozen)
        }
    }
}
