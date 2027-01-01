// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A PDF form's card (PdfFormDialog.qml) at a phone's width, on a stand-in
// for Sioul's PdfForms (pdfforms.rs): the fields of each kind shown by their
// labels, a read-only one shown and not editable; a text typed, a box
// ticked, a button chosen, two of a list ticked, sent to the backend once,
// the changed ones alone, the copy beside the original, said with Open; the
// signature in the form's signature field, then at a place of the last page,
// its sketch shown; a problem said; an XFA form said, with nothing to save;
// a form chosen first when none is given. Every answer comes later, by
// its ticket, as PdfForms gives it off the window's thread: the card opens
// empty and fills in by itself; Save waits for the copy's answer.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    // The window's part the card calls (main.qml).
    property var opened: []
    function openFile(url) {
        root.opened.push(url)
    }
    property var pdfForms: forms

    QtObject {
        id: forms

        property bool xfa: false
        property string problem: ""
        property var filled: []
        // As PdfForms: a ticket now, the answer by `answered` later; held back while `held`.
        signal answered(int ticket, string answer)
        property int next: 0
        property bool held: false
        property var waiting: []
        function later(text) {
            forms.next += 1
            forms.waiting.push({ ticket: forms.next, text: text })
            if (!forms.held)
                Qt.callLater(forms.letGo)
            return forms.next
        }
        function letGo() {
            const due = forms.waiting
            forms.waiting = []
            for (const one of due)
                forms.answered(one.ticket, one.text)
        }
        // Made up: no real form nor person.
        function form(file) {
            return forms.later(forms.read())
        }
        function read() {
            if (forms.xfa)
                return JSON.stringify({ name: "Xfa.pdf", pages: [{ number: 1, width: 210, height: 297 }], fields: [], xfa: "pdf-form-xfa-only", fillable: false, beside: true, copy_name: "Xfa – filled.pdf", signers: [] })
            return JSON.stringify({
                name: "Demande.pdf", pages: [{ number: 1, width: 210, height: 297 }, { number: 2, width: 210, height: 297 }], xfa: "", fillable: true, beside: true,
                copy_name: "Demande – filled.pdf", signers: [{ id: "me", name: "pdf-form-your-signature" }],
                fields: [
                    { name: "identity.name", label: "Nom de naissance", kind: "text", kind_said: "pdf-form-kind-text", value: "", values: [], options: [], multiline: false, comb: false, max_len: 0, read_only: false, required: true, multiple: false, editable: false, date_format: "", places: [{ page: 1, x: 25, y: 22, width: 80, height: 7 }] },
                    { name: "agree", label: "agree", kind: "check", kind_said: "pdf-form-kind-check", value: "", values: [], options: [{ value: "Oui", label: "Oui" }], multiline: false, comb: false, max_len: 0, read_only: false, required: false, multiple: false, editable: false, date_format: "", places: [] },
                    { name: "civility", label: "civility", kind: "radio", kind_said: "pdf-form-kind-radio", value: "", values: [], options: [{ value: "Madame", label: "Madame" }, { value: "Monsieur", label: "Monsieur" }], multiline: false, comb: false, max_len: 0, read_only: false, required: false, multiple: false, editable: false, date_format: "", places: [] },
                    { name: "colours", label: "colours", kind: "list", kind_said: "pdf-form-kind-list", value: "", values: [], options: [{ value: "Rouge", label: "Rouge" }, { value: "Vert", label: "Vert" }, { value: "Bleu", label: "Bleu" }], multiline: false, comb: false, max_len: 0, read_only: false, required: false, multiple: true, editable: false, date_format: "", places: [] },
                    { name: "locked", label: "locked", kind: "text", kind_said: "pdf-form-kind-text", value: "fixed", values: [], options: [], multiline: false, comb: false, max_len: 0, read_only: true, required: false, multiple: false, editable: false, date_format: "", places: [] },
                    { name: "signature", label: "Signature", kind: "signature", kind_said: "pdf-form-kind-signature", value: "", values: [], options: [], multiline: false, comb: false, max_len: 0, read_only: false, required: false, multiple: false, editable: false, date_format: "", places: [{ page: 2, x: 120, y: 240, width: 70, height: 20 }] }
                ]
            })
        }
        function fill(file, values, signature, flatten, target) {
            forms.filled.push({ file: file, values: JSON.parse(values), signature: signature === "" ? null : JSON.parse(signature), flatten: flatten, target: target })
            if (forms.problem !== "")
                return forms.later(JSON.stringify({ error: forms.problem }))
            return forms.later(JSON.stringify({ copy: "/stand-in/Demande – filled.pdf", url: "file:///stand-in/Demande%20%E2%80%93%20filled.pdf", name: "Demande – filled.pdf" }))
        }
        function signatureOf(person) {
            return forms.later("")
        }
    }

    QtObject {
        id: mock

        function text(key) {
            return key
        }
        function textArgs(key, args) {
            return key + ": " + args
        }
        function textWith(key, name, value) {
            return key + ": " + value
        }
    }

    PdfFormDialog {
        id: card

        sioul: mock
        theme: testTheme
        window: root
    }

    TestCase {
        name: "PdfForm"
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

        function init() {
            forms.xfa = false
            forms.problem = ""
            forms.filled = []
            forms.held = false
            forms.waiting = []
            root.opened = []
        }

        function cleanup() {
            card.close()
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            card.begin("/stand-in/Demande.pdf")
            tryVerify(() => card.opened && !card.reading, 2000)
            waitForRendering(card.contentItem)
            compare(FormWalk.typingLost(this, 1, () => [card.contentItem]), [])
        }

        // Each kind by its label; a text typed, a box ticked, a button chosen, two of a list: the changes alone sent once.
        function test_a_form_filled_and_its_copy_saved_beside_it() {
            card.begin("/stand-in/Demande.pdf")
            tryVerify(() => card.opened && !card.reading, 2000)
            waitForRendering(card.contentItem)
            const name = find(card.contentItem, "pdfText:identity.name")
            verify(name !== null && name.visible, "the text, by its label")
            verify(find(card.contentItem, "pdfField:locked") !== null, "a read-only field shown")
            verify(!find(card.contentItem, "pdfText:locked").visible, "never editable")
            verify(find(card.contentItem, "pdfField:signature") === null, "a signature field is no field to type in")
            name.text = "Alix Exemplaire"
            name.textEdited()
            const agree = find(card.contentItem, "pdfCheck:agree")
            agree.checked = true
            agree.toggled()
            const madame = find(card.contentItem, "pdfChoice:civility:Madame")
            madame.checked = true
            madame.toggled()
            for (const colour of ["Rouge", "Bleu"]) {
                const box = find(card.contentItem, "pdfMany:colours:" + colour)
                box.checked = true
                box.toggled()
            }
            find(card.contentItem, "pdfSave").clicked()
            compare(forms.filled.length, 1)
            tryVerify(() => !card.saving, 2000)
            const sent = forms.filled[0]
            compare(sent.file, "/stand-in/Demande.pdf")
            compare(JSON.stringify(sent.values), JSON.stringify({ "identity.name": "Alix Exemplaire", agree: true, civility: "Madame", colours: ["Rouge", "Bleu"] }))
            compare(sent.signature, null, "not signed unless asked")
            compare(sent.target, "", "beside the original")
            compare(sent.flatten, false)
            const saved = find(card.contentItem, "pdfFormSaved")
            verify(saved.visible && saved.text.indexOf("pdf-form-saved") === 0, saved.text)
        }

        // Signed in the form's signature field, then at a place of the last page, its sketch shown.
        function test_a_form_signed_in_its_field_or_at_a_place() {
            card.begin("/stand-in/Demande.pdf")
            tryVerify(() => card.opened && !card.reading, 2000)
            waitForRendering(card.contentItem)
            verify(!find(card.contentItem, "pdfNoSignature").visible, "a signature is kept")
            const sign = find(card.contentItem, "pdfSign")
            verify(sign.visible)
            sign.checked = true
            sign.toggled()
            compare(card.where, "field:signature", "the form's own signature field first")
            find(card.contentItem, "pdfSave").clicked()
            compare(JSON.stringify(forms.filled[0].signature), JSON.stringify({ person: "me", field: "signature" }))
            tryVerify(() => !card.saving, 2000)
            card.where = "place"
            waitForRendering(card.contentItem)
            verify(find(card.contentItem, "pdfSketch").visible, "the page's sketch, to drag the signature on")
            compare(card.signPage, 2, "the last page")
            find(card.contentItem, "pdfFlatten").checked = true
            find(card.contentItem, "pdfSave").clicked()
            const placed = forms.filled[1]
            compare(placed.flatten, true)
            compare(placed.signature.page, 2)
            compare(placed.signature.width, 50)
            verify(placed.signature.x > 100 && placed.signature.y > 200, JSON.stringify(placed.signature))
        }

        // What the backend refuses is said; an XFA form is said, nothing to save.
        function test_a_problem_and_an_xfa_form_are_said() {
            card.begin("/stand-in/Demande.pdf")
            tryVerify(() => card.opened && !card.reading, 2000)
            forms.problem = "pdf-form-too-long"
            find(card.contentItem, "pdfSave").clicked()
            tryVerify(() => !card.saving, 2000)
            const problem = find(card.contentItem, "pdfFormProblem")
            verify(problem.visible && problem.text === "pdf-form-too-long", problem.text)
            card.close()
            forms.xfa = true
            card.begin("/stand-in/Xfa.pdf")
            tryVerify(() => card.opened && !card.reading, 2000)
            waitForRendering(card.contentItem)
            const said = find(card.contentItem, "pdfFormXfa")
            verify(said.visible && said.text === "pdf-form-xfa-only")
            verify(!find(card.contentItem, "pdfSave").visible && !find(card.contentItem, "pdfSaveAs").visible, "nothing to save")
        }

        // Nothing waits on the window's thread: the card opens empty while the form is read, fills in by
        // itself when its answer comes; Save waits for the copy's answer, said then; an answer asked for
        // another form is dropped.
        function test_the_card_fills_in_when_the_answers_come() {
            forms.held = true
            card.begin("/stand-in/Demande.pdf")
            tryVerify(() => card.opened, 2000)
            waitForRendering(card.contentItem)
            verify(card.reading, "the form asked, not read yet")
            compare(find(card.contentItem, "pdfText:identity.name"), null, "nothing of it shown yet")
            verify(!find(card.contentItem, "pdfSave").visible && !find(card.contentItem, "pdfSign").visible, "nothing to save nor sign yet")
            forms.letGo()
            tryVerify(() => !card.reading, 2000)
            waitForRendering(card.contentItem)
            verify(find(card.contentItem, "pdfText:identity.name").visible, "filled in by itself")
            find(card.contentItem, "pdfSave").clicked()
            verify(card.saving && !find(card.contentItem, "pdfSave").enabled, "Save waits for the copy")
            find(card.contentItem, "pdfSave").clicked()
            compare(forms.filled.length, 1, "asked once")
            verify(!find(card.contentItem, "pdfFormSaved").visible, "not said before it is written")
            forms.letGo()
            tryVerify(() => find(card.contentItem, "pdfFormSaved").visible, 2000)
            // Another form begun while the first's answer waits: that answer is dropped.
            card.begin("/stand-in/Demande.pdf")
            const stale = card.formTicket
            forms.xfa = true
            card.begin("/stand-in/Xfa.pdf")
            verify(card.formTicket !== stale)
            forms.letGo()
            tryVerify(() => !card.reading, 2000)
            compare(card.form.name, "Xfa.pdf", "the newest form's answer alone")
        }
    }
}
