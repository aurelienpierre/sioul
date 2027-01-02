// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Correct… » on a paper letter (LetterRecordForm.qml), at a phone's width, on a stand-in for
// Sioul: each field as the letter's record holds it, « to check » in words beside a guess alone;
// « Read again » fills the fields nobody typed in and writes nothing; Save and « Everything is
// right » send every field with what it was as the form opened; a refusal keeps the form open,
// said. Its buttons on the card and on the filed row of the letters read from a scan alone, their
// subject under their sender. Run by tools/qml-test.sh.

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
        signal thingWritten(string token, string answer)
        signal actedOff(string token, string answer)

        // The acts asked off the window's thread, answered by the test.
        property var asked: []
        function actOff(token, act, json) {
            mock.asked = mock.asked.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        function reply(answer) {
            mock.actedOff(mock.asked[mock.asked.length - 1].token, JSON.stringify(answer))
        }

        // Made up: no real sender, no real person.
        function letter(id, more) {
            return Object.assign({
                id: id, sender: "Exemple Energie", subject: "", corrects: true, kind: "bill", kind_label: "a bill", received: "2 November", lines: [], file: "/notes/letters/" + id + ".pdf",
                deadline: "", appointment: false, task: "", project: "", problem: "", linked: false, gone: false, waiting: false, persons: [], tags: [], state: "received", folder: "", written: false, reference: "", porch: true
            }, more)
        }
        function ask(kind, json) {
            if (kind !== "letters-view")
                return ""
            return JSON.stringify({
                inbox: "/notes/letters/inbox", read: true, missing: "", reader: "", projects: [], choices: [{ id: "me", name: "You" }, { id: "lea", name: "Léa" }], folders: [],
                states: [{ id: "received", label: "Received", folders: [] }, { id: "sent", label: "Sent", folders: [] }, { id: "draft", label: "Drafts", folders: [] }],
                letters: [mock.letter("a", { subject: "What your meter says this year" }), mock.letter("w", { corrects: false, written: true, subject: "My request" }), mock.letter("n", {})],
                filed: [{ year: "2026", letters: [mock.letter("f", { subject: "A very long subject that one line of a phone's screen cannot hold whole, so it is cut" }), mock.letter("s", { corrects: false, written: true })] }]
            })
        }
        function text(id) { return id === "qt-locale" ? "en_GB" : id === "letter-record-check" ? "to check" : id }
        function textWith(id) { return id }
        function textCounted(id) { return id }
        function textOf(id) { return id }
        property var chosen: []
        function personAct(token, act, json) {
            mock.chosen = mock.chosen.concat([{ token: token, act: act, json: json }])
        }
        property string status: ""
        function openableUrl(path) { return "file://" + path }
        function config() { return "{}" }
    }

    Component {
        id: formMade

        LetterRecordForm {
            sioul: mock
            theme: testTheme
        }
    }
    Component {
        id: pageMade

        LettersPage {
            anchors.fill: parent
            sioul: mock
            theme: testTheme
            window: root
        }
    }

    SignalSpy {
        id: whomSpy

        signalName: "whomWanted"
    }

    TestCase {
        name: "LetterRecord"
        when: windowShown

        function opened(more) {
            const field = (was, check) => ({ was: was, shown: was, check: check === true })
            return Object.assign({
                id: "a", file: "/notes/letters/a.pdf", gone: false, task: false, event: false, sent: false, whom: { persons: [], for: "Léa MARTIN" },
                kinds: [{ id: "bill", label: "a bill" }, { id: "reminder", label: "a reminder" }, { id: "other", label: "a letter" }],
                fields: {
                    sender: field("Exemple Energie", true), sender_address: field(""), subject: { was: "", shown: "Your meter", check: false }, kind: field("bill"),
                    dated: field("2026-11-01"), amount: { was: "86.40", shown: "86,40", check: false }, deadline: field("2026-11-30"), appointment: field("2026-12-02T14:30"),
                    reference: field("C-1000", true)
                }
            }, more)
        }
        function make(more) {
            mock.asked = []
            const form = createTemporaryObject(formMade, root)
            form.edit("a")
            compare(mock.asked.length, 1)
            compare(mock.asked[0].act, "letter-record")
            compare(mock.asked[0].args, { verb: "open", id: "a" })
            verify(!form.opened, "it opens once read")
            mock.reply(opened(more))
            tryVerify(() => form.opened)
            return form
        }
        function part(form, name) {
            const found = findChild(form.contentItem, name) || findChild(form.footer, name)
            verify(found, name)
            return found
        }
        function checks(form) {
            return form.fields.filter(field => part(form, "letterCheck-" + field).visible)
        }
        function last() {
            return mock.asked[mock.asked.length - 1].args
        }
        function put(field) {
            return last().puts.filter(p => p.field === field)[0]
        }

        // Opened with the record, a guess said in words; saved as opened, each field is as it was shown.
        function test_the_form_holds_the_record_and_says_its_guesses() {
            const form = make()
            compare(checks(form), ["sender", "reference"])
            compare(part(form, "letterCheck-sender").text, "to check")
            compare(part(form, "letterRecordSender").Accessible.name, "letter-record-sender, to check")
            compare(part(form, "letterRecordSubject").Accessible.name, "letter-record-subject")
            verify(!part(form, "letterRecordTask").visible)
            for (const name of ["letterRecordSender", "letterRecordAddress", "letterRecordSubject", "letterRecordKind", "letterRecordReference", "letterRecordSave", "letterRecordRight"]) {
                const entry = part(form, name)
                const at = entry.mapToItem(root, 0, 0)
                verify(at.x >= 0 && at.x + entry.width <= root.width, name + " in the screen")
            }
            part(form, "letterRecordSave").clicked()
            compare(last().verb, "save")
            compare(last().all, false)
            compare(last().puts.length, 9)
            for (const p of last().puts)
                compare(p.now, p.shown, p.field)
            compare(put("amount"), { field: "amount", was: "86.40", shown: "86,40", now: "86,40" })
            compare(put("appointment").now, "2026-12-02T14:30")
            // Asked once until its answer comes.
            const asks = mock.asked.length
            part(form, "letterRecordRight").clicked()
            compare(mock.asked.length, asks)
            mock.reply({ problem: "" })
            tryVerify(() => !form.opened)
        }

        // Its event's own day, said as its task's; a letter sent says to whom; the three dates have
        // their name, « to check » with it.
        function test_dates_have_names_and_an_event_is_said() {
            const field = (was, check) => ({ was: was, shown: was, check: check === true })
            const more = opened({ event: true, sent: true })
            more.fields.dated = field("2026-11-01", true)
            more.fields.deadline = field("2026-11-30", true)
            more.fields.appointment = field("2026-12-02T14:30", true)
            const form = make(more)
            verify(part(form, "letterRecordEvent").visible)
            compare(part(form, "letterRecordSender").Accessible.name, "letter-record-recipient, to check")
            const name = of => findChild(part(form, of), "dateText").Accessible.name
            compare([name("letterRecordDated"), name("letterRecordDeadline"), name("letterRecordAppointment")], ["letter-record-dated, to check", "dated-letter-deadline, to check", "dated-letter-appointment, to check"])
            part(form, "letterRecordDeadline").date = "2026-12-15"
            compare(name("letterRecordDeadline"), "dated-letter-deadline")
            form.close()
            const other = make()
            verify(!part(other, "letterRecordEvent").visible)
            compare(findChild(part(other, "letterRecordDated"), "dateText").Accessible.name, "letter-record-dated")
            other.close()
        }

        // Whom it is for is shown, never typed: « For… » asks for the persons' menu, and what was
        // chosen is read again, the fields left as they are.
        function test_whom_it_is_for_is_shown_and_chosen() {
            const form = make()
            compare(part(form, "letterRecordWhom").text, "Léa MARTIN")
            verify(!part(form, "letterRecordFor").visible, "nobody to choose")
            form.choosable = true
            whomSpy.target = form
            whomSpy.clear()
            part(form, "letterRecordFor").clicked()
            compare(whomSpy.count, 1)
            compare(whomSpy.signalArguments[0][0], { id: "a", persons: [] })
            part(form, "letterRecordSubject").text = "Mine"
            form.readWhom()
            compare(last(), { verb: "whom", id: "a" })
            mock.reply({ persons: ["lea"], for: "Léa" })
            tryVerify(() => part(form, "letterRecordWhom").text === "Léa")
            compare(part(form, "letterRecordSubject").text, "Mine")
            part(form, "letterRecordSave").clicked()
            verify(last().puts.every(p => p.field !== "addressee"))
            mock.reply({ problem: "" })
        }

        // What is changed goes with what it was; « to check » is gone once changed; a refusal is said, what was typed kept.
        function test_a_correction_goes_with_what_it_was() {
            const form = make({ task: true })
            verify(part(form, "letterRecordTask").visible)
            part(form, "letterRecordSender").text = "Exemple Énergie"
            part(form, "letterRecordAddress").text = "12 rue des Tilleuls\n99100 VALBOURG"
            part(form, "letterRecordKind").currentIndex = 1
            part(form, "letterRecordDeadline").date = ""
            part(form, "letterRecordTime").text = ""
            compare(checks(form), ["reference"])
            part(form, "letterRecordSave").clicked()
            compare(put("sender"), { field: "sender", was: "Exemple Energie", shown: "Exemple Energie", now: "Exemple Énergie" })
            compare(put("sender_address").now, "12 rue des Tilleuls\n99100 VALBOURG")
            compare([put("kind").now, put("deadline").now, put("appointment").now], ["reminder", "", "2026-12-02"])
            mock.reply({ problem: "Changed elsewhere" })
            verify(form.opened)
            compare(form.problem, "Changed elsewhere")
            compare(part(form, "letterRecordSender").text, "Exemple Énergie")
            part(form, "letterRecordRight").clicked()
            compare(last().all, true)
            mock.reply({ problem: "" })
            tryVerify(() => !form.opened)
            // Opened again: what was typed before is over.
            form.edit("a")
            mock.reply(opened())
            tryVerify(() => form.opened)
            compare(part(form, "letterRecordSender").text, "Exemple Energie")
            form.close()
        }

        // « Read again » fills the fields left as they were, never one typed in, twice too; nothing is saved by it.
        function test_read_again_fills_what_nobody_typed() {
            const form = make()
            const sender = part(form, "letterRecordSender")
            sender.forceActiveFocus()
            keyClick(Qt.Key_End)
            keyClick("x")
            compare(sender.text, "Exemple Energiex")
            for (let turn = 0; turn < 2; turn += 1) {
                part(form, "letterRecordAgain").clicked()
                compare(last(), { verb: "read", id: "a" })
                mock.reply({ problem: "", why: { date: "2026-12-15", words: "by 15 December" }, fields: { deadline: { shown: "2026-12-15", check: false }, sender: { shown: "Another", check: true }, reference: { shown: "R-2000", check: false }, amount: { shown: "90,00", check: false }, dated: { shown: "2026-11-03", check: false } } })
                wait(0)
                compare(sender.text, "Exemple Energiex")
                compare(part(form, "letterRecordReference").text, "R-2000")
                compare(form.note, turn === 0 ? "letter-record-read" : "letter-record-nothing")
            }
            compare(checks(form), [])
            verify(mock.asked.every(a => a.args.verb !== "save"))
            part(form, "letterRecordSave").clicked()
            compare(put("reference"), { field: "reference", was: "C-1000", shown: "C-1000", now: "R-2000" })
            compare(last().why, { date: "2026-12-15", words: "by 15 December" })
            compare([put("amount").now, put("dated").now, put("subject").now], ["90,00", "2026-11-03", "Your meter"])
            mock.reply({ problem: "" })
            // Read again, then emptied: what was emptied is the value it had.
            const emptied = make({ fields: Object.assign(opened().fields, { reference: { was: "", shown: "", check: false } }) })
            part(emptied, "letterRecordAgain").clicked()
            mock.reply({ problem: "", fields: { reference: { shown: "R-2000", check: false } } })
            part(emptied, "letterRecordReference").text = ""
            part(emptied, "letterRecordRight").clicked()
            compare(put("reference"), { field: "reference", was: "", shown: "R-2000", now: "" })
            mock.reply({ problem: "" })
            // A text not here is said.
            const other = make()
            part(other, "letterRecordAgain").clicked()
            mock.reply({ problem: "No text" })
            compare(part(other, "letterRecordNote").text, "No text")
            other.close()
        }

        // The card and the filed row: the subject under the sender, « Correct… » for the scans alone.
        function test_the_page_shows_subjects_and_corrects_scans() {
            mock.asked = []
            const page = createTemporaryObject(pageMade, root)
            const all = (item, name) => {
                let found = []
                for (const child of item.children || [])
                    found = found.concat(child.objectName === name ? [child] : [], all(child, name))
                return found
            }
            tryVerify(() => all(page, "letterCorrect").length === 5)
            compare(all(page, "letterCorrect").filter(b => b.visible).length, 3)
            const subjects = all(page, "letterSubject").filter(s => s.visible)
            compare(subjects.map(s => s.text.slice(0, 11)), ["What your m", "My request", "A very long"])
            for (const subject of subjects)
                tryVerify(() => subject.mapToItem(root, 0, 0).x + subject.width <= root.width)
            all(page, "letterCorrect").filter(b => b.visible)[2].clicked()
            compare(last(), { verb: "open", id: "f" })
            // Gone meanwhile: said on the page, no form.
            mock.reply({ problem: "It is gone" })
            tryVerify(() => all(page, "letterCorrect").length === 5)
            const said = item => item.text === "It is gone" && item.visible || Array.from(item.children || []).some(said)
            verify(said(page))
            // « For… » in the form: the persons' menu over it, this letter's own ticked, saved at once.
            all(page, "letterCorrect").filter(b => b.visible)[2].clicked()
            mock.reply(opened({ id: "f", whom: { persons: ["lea"], for: "Léa" } }))
            const menuItem = () => findChild(root.Window.window.contentItem.parent || root, "letterForPerson-lea") || findChild(Overlay.overlay, "letterForPerson-lea")
            const forButton = () => findChild(Overlay.overlay, "letterRecordFor")
            tryVerify(() => forButton() !== null && forButton().visible)
            forButton().clicked()
            tryVerify(() => menuItem() !== null && menuItem().visible && menuItem().checked)
            mouseClick(menuItem())
            tryVerify(() => mock.chosen.length === 1)
            compare(JSON.parse(mock.chosen[0].json), { letter: "f", persons: "[]" })
            mock.thingWritten(mock.chosen[0].token, "{}")
            tryVerify(() => last().verb === "whom")
            // Not written: said in the form, over the page.
            mock.reply({ persons: ["lea"], for: "Léa" })
            forButton().clicked()
            tryVerify(() => menuItem() !== null && menuItem().visible)
            mouseClick(menuItem())
            tryVerify(() => mock.chosen.length === 2)
            mock.thingWritten(mock.chosen[1].token, JSON.stringify({ problem: "The ties do not read" }))
            const shows = (item, words) => item.text === words && item.visible || Array.from(item.children || []).some(child => shows(child, words))
            tryVerify(() => shows(Overlay.overlay, "The ties do not read"))
        }
    }
}
