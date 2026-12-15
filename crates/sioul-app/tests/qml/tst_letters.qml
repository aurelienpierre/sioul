// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Letters page (LettersPage.qml) and its cards (LettersSection.qml) at a
// phone's width, 412 points, on a stand-in for Sioul: a letter with a long
// sender, kind and lines, a date asked and its project field, a linked one
// moved away since, one filed; nothing past the screen's edge (review of
// 1017fa4, L3); the waiting first, then the filed by year; each one's quiet
// line said once; a scan a phone cannot link where it is offered as a copy,
// added only once that is chosen; "Add a letter…" asking first which one,
// by keyboard as by pointer, and a phone saying why a letter received is
// added on a computer. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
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

        signal lettersChanged
        signal personsChanged

        // Made up: no real sender, no real person.
        function letters() {
            return JSON.stringify({
                inbox: "/stand-in/letters",
                reader: "",
                missing: "",
                projects: [{ id: "home", title: "Home and its repairs" }],
                letters: [{
                    id: "l1",
                    sender: "Caisse d’allocations familiales de l’Exemple",
                    kind_label: "A request for documents",
                    received: "Wednesday 28 October",
                    lines: ["By Wednesday 18 November: send the requested documents", "Reference 0123456789 for the file of the household"],
                    problem: "",
                    file: "/stand-in/letters/scan.pdf",
                    deadline: "2026-11-18",
                    task: "",
                    appointment: true,
                    project: "",
                    linked: false,
                    gone: false,
                    waiting: false
                }, {
                    id: "l2",
                    sender: "Water board",
                    kind_label: "A bill",
                    received: "Monday 2 November",
                    lines: [],
                    problem: "",
                    file: "/stand-in/Documents/a very long folder name for the scans kept elsewhere/water.pdf",
                    deadline: "",
                    task: "",
                    appointment: false,
                    project: "",
                    linked: true,
                    gone: true,
                    waiting: false
                }],
                filed: [{ year: "2025", letters: [{ id: "l0", sender: "Tax office", kind_label: "A tax notice", received: "Friday 12 September 2025", lines: [], problem: "", file: "/stand-in/letters/2025/notice.pdf", deadline: "", task: "", appointment: false, project: "", linked: false, gone: false, waiting: false }] }]
            })
        }
        function lettersFolder() {
            return "/stand-in/letters"
        }
        // What linking and adding were asked, and what the status line said.
        property var linked: []
        property var added: []
        property string status: ""
        function lettersLink(files) {
            mock.linked = JSON.parse(files)
            // The phone's document Sioul cannot read there later comes back, said.
            return JSON.stringify({ said: "letters-link-phone", add: mock.linked.filter(f => f.startsWith("content:")) })
        }
        function lettersAdd(files) {
            mock.added = JSON.parse(files)
            return "letters-added"
        }
        function textCounted(key, n) {
            return key + " " + n
        }
        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        // The letters' editor (LetterEditor.qml): a source here is its form as JSON.
        property var saved: []
        function letterCompose(before, form, body) {
            return JSON.stringify(Object.assign({}, before === "" ? {} : JSON.parse(before), JSON.parse(form)))
        }
        function letterFields(source) {
            return JSON.stringify({ fields: JSON.parse(source), body: "", error: "", line: 0 })
        }
        function letterUsual(format) {
            return JSON.stringify({ openings: [], closings: [], envelopes: [] })
        }
        function letterPreview(id, source) {
            return JSON.stringify({ pdf: "", pages: 1, remarks: [], attachments: [], paper: "a4", error: "" })
        }
        function letterSave(id, source, folder) {
            mock.saved = mock.saved.concat([{ id: id, source: source, folder: folder }])
            return JSON.stringify({ id: "l9", pdf: "", error: "" })
        }
    }

    LettersPage {
        id: page

        anchors.fill: parent
        sioul: mock
        theme: testTheme
        window: root
    }

    TestCase {
        name: "Letters"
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

        // Every label shown under `item`, in the order drawn, each item once
        // (a view's content item is among its children too).
        function labels(item, found, seen) {
            seen = seen || new Set()
            if (!item || !item.visible || seen.has(item))
                return found
            seen.add(item)
            if (item.text !== undefined && item.text !== "" && item instanceof Label)
                found.push(item.text)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                labels(kids[i], found, seen)
            if (item.contentItem && item.contentItem !== item)
                labels(item.contentItem, found, seen)
            return found
        }

        // A phone's document that cannot be linked where it is: said, then a
        // copy offered; nothing added until the copy is chosen.
        function test_a_scan_a_phone_cannot_link_is_offered_as_a_copy() {
            const doc = "content://org.example.cloud.documents/document/7"
            mock.added = []
            page.section.linkChosen(["file:///stand-in/Documents/water.pdf", doc])
            compare(mock.linked.length, 2, "both asked to be linked")
            compare(mock.status, "letters-link-phone")
            const offer = findChild(page.section, "lettersAddInstead")
            tryVerify(() => offer.item !== null && offer.item.opened)
            compare(offer.item.action, "letters-link-add 1")
            compare(mock.added.length, 0, "nothing added before the copy is chosen")
            offer.item.confirmed()
            compare(mock.added, [doc], "the phone's document alone, as a copy")
            compare(mock.status, "letters-added")
            offer.item.close()
            tryVerify(() => !offer.item.opened)
            // All linked where they are: nothing offered.
            mock.added = []
            page.section.linkChosen(["file:///stand-in/Documents/water.pdf"])
            wait(50)
            verify(!offer.item.opened, "no question when everything was linked")
        }

        // "Reply by letter" on a received letter: a new draft to its sender,
        // its reference as yours; "Add a letter…", then "A letter to write", opens an empty one.
        function test_a_reply_by_letter_opens_a_draft_to_the_sender() {
            page.reload()
            waitForRendering(page)
            tryVerify(() => page.section.shown.letters.length === 2)
            const reply = findChild(page.section, "letterReply")
            verify(reply !== null && reply.visible)
            reply.clicked()
            const loader = findChild(page, "letterEditorLoader")
            tryVerify(() => loader.item !== null && loader.item.opened)
            compare(loader.item.fields.to_name, "Caisse d’allocations familiales de l’Exemple")
            loader.item.close()
            tryVerify(() => !loader.item.opened)
            compare(mock.saved.length, 1, "the reply kept as a draft")
            mock.saved = []
            findChild(page, "lettersAdd").clicked()
            tryVerify(() => page.addForm.opened)
            findChild(page.addForm.contentItem, "lettersAddWrite").clicked()
            tryVerify(() => loader.item.opened && !page.addForm.opened)
            compare(loader.item.fields.to_name || "", "")
            loader.item.close()
            tryVerify(() => !loader.item.opened)
        }

        function test_a_letter_fits_a_phone_s_width() {
            page.reload()
            waitForRendering(page)
            tryVerify(() => page.section.shown.letters.length === 2)
            const over = past(page, [])
            compare(over.join("; "), "", "nothing past 412 points")
        }

        // The waiting first, the filed after by year; a linked scan moved away said once, calmly.
        function test_waiting_then_filed_and_a_scan_gone() {
            page.reload()
            waitForRendering(page)
            const shown = labels(page, [])
            const waiting = shown.indexOf("Caisse d’allocations familiales de l’Exemple · A request for documents")
            const filed = shown.indexOf("letters-filed")
            const year = shown.indexOf("2025")
            verify(waiting >= 0 && filed > waiting && year > filed, shown.join(" | "))
            verify(shown.indexOf("Tax office · A tax notice") > year)
            compare(shown.filter(t => t.startsWith("letters-gone")).length, 1, "the scan moved away, said once")
            compare(shown.filter(t => t.startsWith("letters-linked-here")).length, 0, "gone says it, not linked as well")
        }

        // "Add a letter…" asks first which one, calmly: a letter received (its
        // scan) or a letter to write, each a line and what it does, said to a
        // screen reader too. The first answer holds the focus, Tab moves to
        // the next, Return chooses, Escape closes. A phone offers to write one
        // and says why a letter received is added on a computer.
        function test_add_asks_which_letter_first() {
            page.reload()
            waitForRendering(page)
            const add = findChild(page, "lettersAdd")
            verify(add.visible)
            compare(add.text, "letters-add-letter")
            add.clicked()
            const dialog = page.addForm
            tryVerify(() => dialog.opened)
            compare(dialog.title, "letters-add-which")
            const received = findChild(dialog.contentItem, "lettersAddReceived")
            const write = findChild(dialog.contentItem, "lettersAddWrite")
            verify(received.enabled && write.enabled)
            tryVerify(() => received.activeFocus, 1000, "the first answer holds the focus")
            compare([received.Accessible.name, received.Accessible.description], ["letters-add-received", "letters-add-received-about"])
            compare([write.Accessible.name, write.Accessible.description], ["letters-add-write", "letters-add-write-about"])
            keyClick(Qt.Key_Tab)
            tryVerify(() => write.activeFocus, 1000, "Tab moves to the other answer")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !dialog.opened)
            // Return chooses the answer that holds the focus: the editor opens, the card closes.
            add.clicked()
            tryVerify(() => dialog.opened)
            write.forceActiveFocus()
            keyClick(Qt.Key_Return)
            const loader = findChild(page, "letterEditorLoader")
            tryVerify(() => loader.item !== null && loader.item.opened && !dialog.opened)
            loader.item.close()
            tryVerify(() => !loader.item.opened)
            // A phone: a letter received is shown, not offered, with why; to write one holds the focus.
            page.place = false
            add.clicked()
            tryVerify(() => dialog.opened)
            verify(!received.enabled && received.visible)
            compare(received.Accessible.description, "letters-add-received-phone")
            tryVerify(() => write.activeFocus, 1000, "the answer a phone offers holds the focus")
            findChild(dialog.contentItem, "lettersAddCancel").clicked()
            tryVerify(() => !dialog.opened)
            page.place = true
        }
    }
}
