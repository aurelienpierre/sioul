// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The letters' editor (LetterEditor.qml) on a stand-in for Sioul: a new
// letter composed from the form, its page previewed and its remarks said,
// saved when the editor closes; at a phone's width one pane at a time,
// nothing past the screen's edge, and both panes on a computer; a card
// picked writes its name and address out; a header that does not read
// keeps the text and says its line; a sent letter stays as it left; "Mark
// as sent" gives the day, the way and the tracking number; files attached
// after one card of questions, a picture turned, a PDF's pages asked again,
// one removed, a copy given copies of its own. Every name, address and file
// is invented. Run by tools/qml-test.sh.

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
        property string refusal: ""
        // The refusal is of the header, typed as text.
        property bool unread: false
        property var named: []
        property var marked: []
        property int previews: 0
        property string state: "draft"
        property var attachedCalls: []
        property var detached: []
        property var copied: []
        // Sioul's acts made off the window's thread (`actOff`, answered by `actedOff`): set
        // by a test to a function that keeps what was asked; unset, the old doors answer at once.
        property var actOff: undefined
        // What a letter opened holds ("" for the usual one), its source's stamp, why it can't be read;
        // what a save answers of the text kept beside, under which id.
        property string shown: ""
        property string stamp: "one"
        property string unopened: ""
        property string beside: ""
        signal actedOff(string token, string answer)

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
        function textCounted(key, n) {
            return key + ": " + n
        }
        // A source here is "SRC|" and its form and body as JSON; "broken" does not read.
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
        // The attachments as the source lists them, each said by its kind and its options.
        function letterPreview(id, source) {
            mock.previews += 1
            const fields = source.startsWith("SRC|") ? JSON.parse(source.slice(4)).fields : {}
            const attached = (fields.attachments || []).map(a => ({ file: a.file, kind: a.file.endsWith(".pdf") ? "pdf" : "picture", said: (a.file.endsWith(".pdf") ? "PDF" : "Picture") + (a.layout === "packed" ? ", packed" : "") + (a.turn ? ", turned " + a.turn : "") }))
            return JSON.stringify({ pdf: "", pages: 1, remarks: ["Fits a DL. Fits a C5."], attachments: attached, paper: "a4", error: "" })
        }
        // A file looked at: a .pdf has two pages, its second US Letter unless page 1 alone is kept; a .txt is neither PDF nor picture.
        function letterLook(id, source, url, pages) {
            const name = url.slice(url.lastIndexOf("/") + 1).replace("attached:", "")
            if (name.endsWith(".pdf")) {
                const differ = pages === "1" ? [] : [2]
                return JSON.stringify({ name: name, kind: "pdf", pages_in_file: 2, sizes: ["a4", "letter"], kept: pages === "1" ? [1] : [1, 2], differ: differ, annotations: false, paper: "a4", other: "letter", size_line: differ.length > 0 ? "Page 2 is US Letter; this letter is A4." : "", resize: "Resize them to A4", change: "Make the whole letter US Letter", error: "" })
            }
            if (name.endsWith(".txt"))
                return JSON.stringify({ name: name, kind: "unknown", error: "" })
            return JSON.stringify({ name: name, kind: "picture", error: "" })
        }
        function withAttachments(source, change) {
            const made = source.startsWith("SRC|") ? JSON.parse(source.slice(4)) : { fields: {}, body: "" }
            made.fields.attachments = change(made.fields.attachments || [])
            return "SRC|" + JSON.stringify(made)
        }
        function letterAttach(id, source, url, options) {
            const name = url.slice(url.lastIndexOf("/") + 1)
            mock.attachedCalls = mock.attachedCalls.concat([{ id: id, name: name, options: JSON.parse(options) }])
            return JSON.stringify({ source: mock.withAttachments(source, list => list.concat([Object.assign({ file: name }, JSON.parse(options))])), file: name, error: "" })
        }
        function letterDetach(id, source, file) {
            mock.detached = mock.detached.concat([file])
            return JSON.stringify({ source: mock.withAttachments(source, list => list.filter(a => a.file !== file)), error: "" })
        }
        function letterCopyAttachments(from, id, source) {
            mock.copied = [from, id]
            return JSON.stringify({ source: mock.withAttachments(source, list => [{ file: "form.pdf" }]), error: "" })
        }
        function letterOpen(id) {
            if (mock.unopened !== "")
                return JSON.stringify({ id: id, error: mock.unopened })
            if (mock.shown !== "")
                return JSON.stringify({ id: id, source: mock.shown, stamp: mock.stamp, state: mock.state, pdf: "", written: true, error: "" })
            const source = "SRC|" + JSON.stringify({ fields: { to_name: "Caisse des eaux du Val", to_address: "12 rue des Tilleuls\n69003 Lyon", subject: "Résiliation" }, body: "Je résilie." })
            return JSON.stringify({ id: id, source: source, stamp: mock.stamp, state: mock.state, pdf: mock.state === "sent" ? "" : "", folder: "", written: true, error: "" })
        }
        function letterSave(id, source, folder, stamp) {
            mock.saved = mock.saved.concat([{ id: id, source: source, folder: folder, stamp: stamp }])
            if (mock.refusal !== "")
                return JSON.stringify({ id: id, pdf: "", error: mock.refusal, unread: mock.unread })
            if (mock.beside !== "")
                return JSON.stringify({ id: mock.beside, pdf: "", stamp: mock.stamp, kept: "kept beside", error: "" })
            return JSON.stringify({ id: id === "" ? "2026-12-12-0000abcd" : id, pdf: "", stamp: mock.stamp, error: "" })
        }
        function letterNameAfter(id) {
            mock.named = mock.named.concat([id])
            return "/letters/" + id + ".pdf"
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
    SignalSpy {
        id: refusedSpy

        target: editor
        signalName: "refused"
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

        // Every item named `name` under `item`, shown or not.
        function named(item, name, found) {
            if (!item)
                return found
            if (item.objectName === name)
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                named(kids[i], name, found)
            if (item.contentItem && item.contentItem !== item)
                named(item.contentItem, name, found)
            return found
        }

        function init() {
            mock.shown = ""
            mock.stamp = "one"
            mock.unopened = ""
            mock.beside = ""
            mock.composed = []
            mock.saved = []
            mock.marked = []
            mock.previews = 0
            mock.state = "draft"
            mock.attachedCalls = []
            mock.detached = []
            mock.copied = []
            root.width = 412
        }

        function cleanup() {
            mock.refusal = ""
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

        // « Sentence ▾ » above the text: written into the letter where the cursor is; the sheet
        // goes through the attachments' card, as a file chosen.
        function test_a_ready_sentence_and_the_sheet() {
            editor.newLetter({ to_name: "Office des Formulaires" }, "", "Bonjour.")
            tryVerify(() => editor.opened)
            const button = findChild(editor.contentItem, "phraseButton")
            const body = findChild(editor.contentItem, "letterBody")
            verify(button.visible)
            body.cursorPosition = 8
            button.pick("W/S/A & B.md")
            compare(editor.body, "Bonjour.See you on … then.")
            compare(body.text, editor.body)
            compare(body.selectedText, "…")
            verify(editor.source.indexOf("See you on") > 0, "in the letter's source")
            compare(mock.writtenAsked[0].name, "Office des Formulaires")
            findChild(editor.contentItem, "letterAttachSheet").clicked()
            tryVerify(() => editor.attachForm.opened)
            compare(editor.letterId, "2026-12-12-0000abcd", "a new letter saved first")
            compare(editor.attachForm.askedModel.get(0).url, "file:///stand-in/My%20sheet.pdf")
            editor.attachForm.close()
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

        // Several recipients: each one's fields in the form when pressed, all of them in the source.
        function test_a_letter_to_several_recipients() {
            const names = () => JSON.stringify(JSON.parse(editor.source.slice(4)).fields.to.map(r => r.name || ""))
            editor.newLetter({ to_name: "Lucie Exemple", to_address: "75001 Paris" }, "")
            tryVerify(() => editor.opened)
            verify(!findChild(editor, "letterToRemove").visible)
            findChild(editor, "letterToAdd").clicked()
            compare(editor.fields.to_at, 1)
            compare(editor.fields.to_name, "")
            compare(editor.fields.to_address, "")
            verify(!findChild(editor, "letterToAdd").visible)
            editor.setField("to_name", "Mairie de l’Exemple")
            tryVerify(() => named(editor, "letterTo1", []).length > 0)
            compare(named(editor, "letterTo1", [])[0].text, "Mairie de l’Exemple")
            named(editor, "letterTo0", [])[0].clicked()
            compare(editor.fields.to_name, "Lucie Exemple")
            compare(editor.fields.to_address, "75001 Paris")
            compare(names(), JSON.stringify(["Lucie Exemple", "Mairie de l’Exemple"]))
            findChild(editor, "letterToRemove").clicked()
            compare(editor.fields.to_name, "Mairie de l’Exemple")
            compare(names(), JSON.stringify(["Mairie de l’Exemple"]))
            verify(!findChild(editor, "letterToRemove").visible)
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

        // The signature's picture: off until asked for, written into the source, never on a letter written again from this one.
        function test_the_signatures_picture_is_asked_for_letter_by_letter() {
            editor.newLetter({}, "")
            tryVerify(() => editor.opened)
            editor.setField("subject", "Relevé")
            const picture = findChild(editor.contentItem, "letterSignaturePicture")
            verify(picture !== null && !picture.checked)
            picture.checked = true
            picture.toggled()
            compare(editor.fields.signature_picture, true)
            editor.copyLetter()
            compare(editor.fields.subject, "Relevé")
            verify(!editor.fields.signature_picture)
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
            // Its foot's buttons inside the dialog, on both edges (review 96 R96-4).
            waitForRendering(editor.sentForm.footer)
            for (const b of [findChild(editor.sentForm.footer, "dialogCancel"), findChild(editor.sentForm.footer, "letterSentConfirm")])
                verify(b.mapToItem(editor.sentForm.footer, 0, 0).x >= 0 && b.mapToItem(editor.sentForm.footer, b.width, 0).x <= editor.sentForm.footer.width + 0.5, b.objectName + " inside the dialog")
            const form = editor.sentForm.contentItem
            findChild(form, "letterSentHow").currentIndex = 1
            findChild(form, "letterSentTracking").text = "1A23456"
            findChild(form, "letterSentDay").text = "2026-12-14"
            findChild(editor.sentForm.footer, "letterSentConfirm").clicked()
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

        // A file chosen on a phone is looked at, then attached, off the window's thread
        // (`actOff`): the card says the reading and its button waits until the look comes;
        // while the copy is made the editor waits, nothing attached by the window itself;
        // the answer's source is adopted and saved.
        function test_a_file_chosen_is_looked_at_and_attached_off_the_window_s_thread() {
            const asked = []
            mock.actOff = (token, act, json) => {
                if (act !== "letter-preview")
                    asked.push({ token: token, act: act, json: JSON.parse(json) })
            }
            try {
                editor.newLetter({ to_name: "Office des Formulaires" }, "", "Ci-joint.")
                tryVerify(() => editor.opened)
                verify(editor.save())
                const doc = "content://org.example.cloud.documents/document/form.pdf"
                editor.lookAt([doc])
                const dialog = editor.attachForm
                tryVerify(() => dialog.opened)
                compare(asked.length, 1)
                compare(asked[0].act, "letter-look")
                compare(asked[0].json.url, doc)
                verify(dialog.reading, "the file is being read")
                tryVerify(() => findChild(dialog.contentItem, "letterAttachReading").visible)
                verify(!findChild(dialog.footer, "letterAttachConfirm").enabled, "nothing to confirm before the look")
                mock.actedOff(asked[0].token, mock.letterLook("", "", doc, ""))
                tryVerify(() => !dialog.reading)
                tryVerify(() => findChild(dialog.contentItem, "letterAttachSize").visible)
                verify(findChild(dialog.footer, "letterAttachConfirm").enabled)
                // An answer to an older ask changes nothing.
                mock.actedOff(asked[0].token, JSON.stringify({ name: "other.png", kind: "picture" }))
                compare(dialog.pictures, 0)
                const before = mock.attachedCalls.length
                findChild(dialog.footer, "letterAttachConfirm").clicked()
                tryVerify(() => !dialog.opened)
                compare(asked.length, 2)
                compare(asked[1].act, "letter-attach")
                compare(asked[1].json.items.length, 1)
                compare(asked[1].json.items[0].url, doc)
                verify(editor.attaching, "the editor waits for the copy")
                verify(!editor.contentItem.enabled, "nothing typed meanwhile")
                compare(findChild(editor.contentItem, "letterAttach").text, "import-reading")
                compare(mock.attachedCalls.length, before, "nothing attached on the window's thread")
                const saved = mock.saved.length
                mock.actedOff(asked[1].token, JSON.stringify({ source: mock.withAttachments(asked[1].json.source, list => list.concat([{ file: "form.pdf" }])), error: "" }))
                tryVerify(() => !editor.attaching)
                verify(editor.contentItem.enabled)
                compare(editor.fields.attachments.length, 1)
                verify(mock.saved.length > saved, "saved with its attachment")
                // The letter closed while its file is copied, and another one shown: each keeps its words.
                editor.lookAt([doc])
                mock.actedOff(asked[2].token, mock.letterLook("", "", doc, ""))
                tryVerify(() => !dialog.reading)
                findChild(dialog.footer, "letterAttachConfirm").clicked()
                const first = editor.letterId
                editor.close()
                tryVerify(() => !editor.opened)
                verify(editor.openLetter("2026-12-13-00000001"))
                verify(!editor.attaching && editor.contentItem.enabled)
                const [shown, before2] = [editor.source, mock.saved.length]
                const made = asked[3].json.source.replace("Ci-joint.", "Ci-joint, deux.")
                verify(made !== asked[3].json.source)
                mock.actedOff(asked[3].token, JSON.stringify({ source: made, error: "" }))
                compare(editor.source, shown)
                compare(mock.saved.slice(before2).map(s => [s.id, s.source]), [[first, made]])
            } finally {
                mock.actOff = undefined
            }
        }

        // Files attached: a new letter saved first; each file looked at, then
        // one card of questions (all pages or some, the US Letter page
        // resized, the paper changed or kept, pictures one per page or on the
        // fewest pages); attached in order, a file neither PDF nor picture left
        // out; then saved, and each attachment said with its actions.
        function test_files_are_attached_after_one_card_of_questions() {
            editor.newLetter({ to_name: "Office des Formulaires" }, "", "Ci-joint.")
            tryVerify(() => editor.opened)
            verify(findChild(editor.contentItem, "letterAttachmentsNone").visible)
            verify(editor.save())
            compare(editor.letterId, "2026-12-12-0000abcd", "a new letter saved first")
            editor.lookAt(["file:///stand-in/form.pdf", "file:///stand-in/card.png", "file:///stand-in/photo.jpg", "file:///stand-in/note.txt"])
            const dialog = editor.attachForm
            tryVerify(() => dialog.opened)
            compare(dialog.pictures, 2)
            verify(dialog.packed, "two pictures: the fewest pages chosen first")
            const card = dialog.contentItem
            const size = findChild(card, "letterAttachSize")
            tryVerify(() => size.visible)
            compare(size.text, "Page 2 is US Letter; this letter is A4.")
            verify(findChild(card, "letterAttachResize").checked, "resized by default")
            verify(findChild(card, "letterAttachChangePaper").visible)
            verify(named(card, "letterAttachUnread", []).some(l => l.visible && l.text === "letter-attach-unread: note.txt"), "the text file said")
            // Page 1 alone: its size no longer differs; both pages: it does again.
            findChild(card, "letterAttachSomePages").clicked()
            const pages = findChild(card, "letterAttachPages")
            tryVerify(() => pages.visible)
            pages.text = "1"
            pages.editingFinished()
            tryVerify(() => !findChild(card, "letterAttachSize").visible)
            pages.text = "1-2"
            pages.editingFinished()
            tryVerify(() => findChild(card, "letterAttachSize").visible)
            findChild(card, "letterAttachKeep").clicked()
            findChild(card, "letterAttachOnePerPage").clicked()
            verify(!dialog.packed)
            findChild(dialog.footer, "letterAttachConfirm").clicked()
            tryVerify(() => !dialog.opened)
            compare(mock.attachedCalls.map(c => c.name), ["form.pdf", "card.png", "photo.jpg"], "the text file left out")
            verify(mock.attachedCalls.every(c => c.id === "2026-12-12-0000abcd"))
            compare(mock.attachedCalls[0].options, { pages: "1-2", fit: "", layout: "" })
            compare(mock.attachedCalls[1].options, { pages: "", fit: "", layout: "" }, "one per page, no PDF's options")
            compare(editor.fields.attachments.length, 3)
            verify(mock.saved.length >= 2, "saved with its attachments")
            tryVerify(() => editor.attached.length === 3)
            verify(!findChild(editor.contentItem, "letterAttachmentsNone").visible)
            const first = findChild(editor.contentItem, "letterAttachment_0")
            verify(findChild(first, "letterAttachmentPages").visible && !findChild(first, "letterAttachmentTurn").visible)
            // Two pictures on the fewest pages, asked again: packed.
            editor.lookAt(["file:///stand-in/a.png", "file:///stand-in/b.png"])
            tryVerify(() => dialog.opened)
            findChild(dialog.contentItem, "letterAttachFewest").clicked()
            findChild(dialog.footer, "letterAttachConfirm").clicked()
            tryVerify(() => !dialog.opened)
            compare(mock.attachedCalls.slice(3).map(c => c.options.layout), ["packed", "packed"])
        }

        // A picture turned a quarter at each press; a PDF's pages asked again,
        // the whole letter put on US Letter; one removed, the other kept.
        function test_an_attachment_is_turned_asked_again_or_removed() {
            editor.newLetter({}, "", "")
            tryVerify(() => editor.opened)
            verify(editor.save())
            editor.lookAt(["file:///stand-in/form.pdf", "file:///stand-in/card.png"])
            tryVerify(() => editor.attachForm.opened)
            verify(!editor.attachForm.packed, "one picture: one per page")
            findChild(editor.attachForm.footer, "letterAttachConfirm").clicked()
            tryVerify(() => editor.attached.length === 2)
            compare(mock.attachedCalls[0].options.fit, "resize")
            editor.turn(1)
            compare(editor.fields.attachments[1].turn, 90)
            editor.turn(1)
            editor.turn(1)
            editor.turn(1)
            compare(editor.fields.attachments[1].turn, 0, "four quarters: upright again")
            editor.editPages(0)
            tryVerify(() => editor.attachForm.opened)
            compare(editor.attachForm.mode, "edit")
            findChild(editor.attachForm.contentItem, "letterAttachChangePaper").clicked()
            findChild(editor.attachForm.footer, "letterAttachConfirm").clicked()
            tryVerify(() => !editor.attachForm.opened)
            compare(editor.fields.paper, "letter", "the whole letter on US Letter")
            compare(editor.fields.attachments[0].fit, "")
            editor.detach("form.pdf")
            compare(mock.detached, ["form.pdf"])
            compare(editor.fields.attachments.map(a => a.file), ["card.png"])
            tryVerify(() => editor.attached.length === 1)
            const row = findChild(editor.contentItem, "letterAttachment_0")
            verify(findChild(row, "letterAttachmentTurn").visible && !findChild(row, "letterAttachmentPages").visible)
            compare(findChild(row, "letterAttachmentRemove").Accessible.description, "letter-editor-attachment-remove-about")
        }

        // The bar formats the letter's text, in the letter itself; what the page cannot print is not offered.
        function test_the_bar_formats_the_letter() {
            editor.newLetter({ to_name: "Caisse" }, "", "Bonjour à vous.")
            tryVerify(() => editor.opened)
            const body = findChild(editor.contentItem, "letterBody")
            const bar = findChild(editor.contentItem, "markdownBar")
            verify(bar.visible)
            compare(bar.offered.filter(id => id === "tick" || id === "strike"), [])
            body.select(0, 7)
            findChild(bar, "markdown-italic").clicked()
            compare([editor.body, body.selectedText], ["*Bonjour* à vous.", "Bonjour"])
            for (let i = 0; i < 2 && editor.body !== "Bonjour à vous."; ++i)
                body.undo()
            compare(editor.body, "Bonjour à vous.")
            editor.close()
            tryVerify(() => !editor.visible)
        }

        // A letter that cannot be written never closes with its words: it comes back with why, and
        // closes without being saved only when asked.
        function test_a_letter_refused_stays_open_with_its_words() {
            editor.newLetter({ to_name: "Caisse" }, "", "")
            tryVerify(() => editor.opened)
            editor.setField("subject", "Ten minutes of writing")
            mock.refusal = "The disk is full."
            findChild(editor.header, "letterClose").clicked()
            tryVerify(() => editor.opened && editor.unwritten)
            compare([editor.problem, editor.fields.subject, editor.dirty], ["The disk is full.", "Ten minutes of writing", true])
            const body = findChild(editor.contentItem, "letterBody")
            body.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            tryVerify(() => mock.saved.length === 2)
            tryVerify(() => editor.opened)
            tryVerify(() => body.activeFocus, 1000, "typed in again")
            const unsaved = findChild(editor.header, "letterCloseUnsaved")
            verify(unsaved.visible)
            // The disk has room again: closing writes it.
            mock.refusal = ""
            findChild(editor.header, "letterClose").clicked()
            tryVerify(() => !editor.visible)
            compare(mock.saved.length, 3)
            wait(50)
            verify(!editor.visible)
            editor.newLetter({}, "", "")
            tryVerify(() => editor.opened)
            verify(!unsaved.visible, "another letter")
            mock.refusal = "The disk is full."
            editor.close()
            tryVerify(() => editor.opened && unsaved.visible)
            unsaved.clicked()
            tryVerify(() => !editor.visible)
            wait(50)
            verify(!editor.visible, "closed for good")
            compare(mock.saved.length, 4)
        }

        // "Write again from this one" takes what the source typed as text says, and never another
        // letter's words; a copy answers nothing of itself.
        function test_a_copy_is_made_from_the_source_as_it_is() {
            editor.openLetter("2026-12-12-1111aaaa")
            tryVerify(() => editor.opened)
            editor.textMode = true
            editor.setSource("SRC|" + JSON.stringify({ fields: { to_name: "Mairie", answers: "sioul:letter/in", attachments: [{ file: "form.pdf" }] }, body: "Typed as text." }))
            editor.copyLetter()
            compare([editor.fields.to_name, editor.body, editor.fields.answers], ["Mairie", "Typed as text.", undefined])
            compare(mock.copied[0], "2026-12-12-1111aaaa", "its attachment too")
            // One whose header does not read, after a letter that did.
            mock.shown = "broken"
            editor.openLetter("2026-12-12-2222bbbb")
            compare([editor.body, editor.fields.to_name, editor.textMode], ["", undefined, true])
            const saved = mock.saved.length
            editor.copyLetter()
            compare([editor.letterId, mock.saved.length], ["2026-12-12-2222bbbb", saved], "not copied")
            verify(editor.problem !== "")
        }

        // A letter that can't be read is said and not opened, never shown empty; one open stays.
        function test_a_letter_that_cannot_be_read_is_not_opened() {
            mock.unopened = "No permission."
            refusedSpy.clear()
            verify(!editor.openLetter("2026-12-12-1111aaaa"))
            wait(20)
            verify(!editor.visible)
            compare([refusedSpy.count, refusedSpy.count > 0 ? refusedSpy.signalArguments[0][0] : ""], [1, "No permission."])
            mock.unopened = ""
            editor.openLetter("2026-12-12-1111aaaa")
            tryVerify(() => editor.opened)
            mock.unopened = "No permission."
            editor.openLetter("2026-12-12-1111aaaa")
            compare([editor.body, editor.problem], ["Je résilie.", "No permission."])
            compare(mock.saved.length, 0)
        }

        // Changed by an agent or another device while it is open: the text typed here is kept beside,
        // said, the window shown once more; the next save goes on from there.
        function test_a_text_kept_beside_is_said() {
            editor.openLetter("2026-12-12-1111aaaa")
            tryVerify(() => editor.opened)
            editor.setBody("Typed here.")
            mock.beside = "2026-12-12-3333cccc"
            mock.stamp = "two"
            editor.close()
            tryVerify(() => mock.saved.length === 1)
            compare(mock.saved[0].stamp, "one", "the one read")
            tryVerify(() => editor.opened)
            const line = findChild(editor.contentItem, "letterElsewhere")
            compare([editor.letterId, line.visible, line.text, editor.body], ["2026-12-12-3333cccc", true, "kept beside", "Typed here."])
            mock.beside = ""
            editor.setBody("Typed here again.")
            editor.close()
            tryVerify(() => mock.saved.length === 2)
            compare([mock.saved[1].id, mock.saved[1].stamp], ["2026-12-12-3333cccc", "two"])
            wait(50)
            verify(!editor.visible)
        }

        // Its PDF is made again before it leaves, its source maybe come without it; and not marked
        // as sent once another writer changed it while the day was typed.
        function test_what_leaves_is_what_the_letter_says() {
            editor.openLetter("2026-12-13-00000001")
            tryVerify(() => editor.opened)
            const saved = mock.saved.length
            verify(editor.settled())
            compare(mock.saved.length, saved)
            verify(editor.settled(true))
            compare(mock.saved.length, saved + 1)
            compare(mock.saved[saved].source, editor.source)
            editor.setField("subject", "Autre")
            verify(editor.settled(true))
            compare(mock.saved.length, saved + 2, "made once")
            mock.marked = []
            findChild(editor.header, "letterMarkSent").clicked()
            tryVerify(() => editor.sentForm.opened)
            const was = mock.stamp
            mock.stamp = "another"
            editor.sentForm.confirm()
            mock.stamp = was
            compare(mock.marked, [])
            verify(!editor.sentForm.opened && editor.letterState === "draft" && editor.elsewhere !== "")
        }

        // Nothing typed here, changed elsewhere: shown as it is now before anything is sent,
        // printed or copied.
        function test_a_letter_changed_elsewhere_is_shown_before_it_is_sent() {
            editor.openLetter("2026-12-12-1111aaaa")
            tryVerify(() => editor.opened)
            mock.stamp = "two"
            mock.shown = "SRC|" + JSON.stringify({ fields: { to_name: "Mairie" }, body: "Theirs." })
            findChild(editor.header, "letterMarkSent").clicked()
            verify(!editor.sentForm.opened && !editor.sentForm.visible)
            compare([editor.body, editor.elsewhere, mock.saved.length], ["Theirs.", "letter-editor-changed-elsewhere", 0])
            findChild(editor.header, "letterMarkSent").clicked()
            tryVerify(() => editor.sentForm.opened)
            editor.sentForm.close()
            compare([mock.saved.length, mock.saved[0].stamp, mock.saved[0].source], [1, "two", mock.shown], "its PDF made again from what is shown")
        }

        // The page rendered off the window's thread, one at a time: what was typed meanwhile after
        // it, a letter shown before for nothing, and a problem said since kept.
        function test_the_page_is_rendered_off_the_window_s_thread() {
            const asked = []
            const answer = pdf => JSON.stringify({ pdf: pdf, pages: 1, remarks: [], attachments: [], error: "" })
            mock.actOff = (token, act, json) => asked.push({ token: token, act: act, json: JSON.parse(json) })
            try {
                const before = mock.previews
                editor.openLetter("2026-12-12-1111aaaa")
                tryVerify(() => editor.opened)
                compare([asked.length, asked[0].act, mock.previews], [1, "letter-preview", before])
                editor.setBody("One.")
                editor.render()
                editor.setBody("Two.")
                editor.render()
                compare(asked.length, 1, "one at a time")
                editor.problem = "Said since."
                mock.actedOff(asked[0].token, answer("/first.pdf"))
                compare([editor.preview, editor.problem, asked.length], ["/first.pdf", "Said since.", 2])
                verify(asked[1].json.source.includes("Two."))
                editor.openLetter("2026-12-12-4444dddd")
                compare([editor.preview, asked.length, asked[2].json.id], ["", 3, "2026-12-12-4444dddd"])
                mock.actedOff(asked[1].token, answer("/second.pdf"))
                compare(editor.preview, "", "another letter's page")
                mock.actedOff(asked[2].token, answer("/third.pdf"))
                compare(editor.preview, "/third.pdf")
            } finally {
                mock.actOff = undefined
            }
        }

        // By itself, a refusal is not said while one types.
        function test_a_letter_written_by_itself_says_no_refusal() {
            editor.newLetter({}, "", "")
            tryVerify(() => editor.opened)
            mock.refusal = "line 3"
            mock.unread = true
            verify(!editor.save(true))
            compare([editor.problem, editor.dirty], ["", true])
            // Left as it was for half a minute: the letter is kept nowhere, said.
            verify(!editor.save(true))
            compare(editor.problem, "line 3")
            mock.refusal = ""
            mock.unread = false
            verify(editor.save(true))
            compare([editor.problem, editor.dirty], ["", false])
        }

        // A full disk is said at once, and as long as it lasts, even by itself.
        function test_a_letter_that_cannot_be_kept_says_so() {
            editor.newLetter({}, "", "")
            tryVerify(() => editor.opened)
            mock.refusal = "The disk is full."
            verify(!editor.save(true))
            compare(editor.problem, "The disk is full.")
            editor.setField("subject", "More words")
            wait(400)
            compare(editor.problem, "The disk is full.")
            mock.refusal = ""
            verify(editor.save(true))
            compare(editor.problem, "")
        }

        // First written by itself, its recipient half typed: its files named again once it is closed.
        function test_a_letter_first_written_by_itself_is_named_after_its_recipient() {
            mock.named = []
            editor.newLetter({ to_name: "Cai" }, "", "")
            tryVerify(() => editor.opened)
            verify(editor.save(true))
            compare(mock.named, [])
            findChild(editor.header, "letterClose").clicked()
            tryVerify(() => !editor.visible)
            compare(mock.named, [editor.letterId])
            compare(editor.pdf, "/letters/" + editor.letterId + ".pdf")
            editor.newLetter({ to_name: "Caisse" }, "", "")
            tryVerify(() => editor.opened)
            verify(editor.save())
            compare(mock.named.length, 1, "its name was settled at once")
        }

        // Written again from a letter with attachments: the copy gets copies of its own.
        function test_a_copy_gets_copies_of_the_attachments() {
            editor.openLetter("l1")
            tryVerify(() => editor.opened)
            editor.setField("attachments", [{ file: "form.pdf" }])
            editor.render()
            compare(editor.attached.length, 1)
            editor.copyLetter()
            compare(mock.copied, ["l1", "2026-12-12-0000abcd"])
            compare(editor.letterId, "2026-12-12-0000abcd")
            compare(editor.fields.attachments.map(a => a.file), ["form.pdf"])
        }
    }
}
