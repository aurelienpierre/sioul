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

    property var senders: []
    function openSender(who) {
        root.senders = root.senders.concat([who])
    }

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal lettersChanged
        signal personsChanged
        signal thingWritten(string token, string answer)

        // A person's acts (`personAct`), answered by a test; the old synchronous writer counted.
        property var acts: []
        function personAct(token, act, json) {
            mock.acts = mock.acts.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        // A date's acts (`datedAct`), answered late by a test; the old synchronous doors counted.
        property var dated: []
        function datedAct(token, act, json) {
            mock.dated = mock.dated.concat([{ token: token, act: act, args: JSON.parse(json) }])
        }
        property int doors: 0
        function letterTask(id) {
            mock.doors += 1
            return ""
        }
        function letterEvent(id) {
            mock.doors += 1
            return ""
        }
        function letterDone(id, project) {
            mock.doors += 1
            return ""
        }
        property int forHere: 0
        function setLetterFor(id, persons) {
            mock.forHere += 1
            return ""
        }

        // Made up: no real sender, no real person.
        // The page asks its letters off the window's thread (`ask("letters-view")`); held, the
        // answer waits for `answered`. The old synchronous door counted.
        property bool held: false
        property int lettersAsks: 0
        property int lettersDoor: 0
        signal answered(string key, string answer)
        function ask(kind, json) {
            if (kind !== "letters-view")
                return ""
            mock.lettersAsks += 1
            return mock.held ? "" : mock.lettersJson()
        }
        function letters() {
            mock.lettersDoor += 1
            return mock.lettersJson()
        }
        function lettersJson() {
            return JSON.stringify({
                inbox: "/stand-in/letters",
                reader: "",
                missing: "",
                projects: [{ id: "home", title: "Home and its repairs" }],
                // Whom a letter may be for (« Pour… »): you and an invented child.
                choices: [{ id: "me", name: "You" }, { id: "p-lea", name: "Léa" }],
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
        // Sioul's acts made off the window's thread (`actOff`, answered by `actedOff`): set
        // by a test to a function that keeps what was asked; unset, the old doors answer at once.
        property var actOff: undefined
        signal actedOff(string token, string answer)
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
        function letterNameAfter(id) {
            return "/letters/" + id + ".pdf"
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

        // Every label or value to copy (CopyText) shown under `item`, in the order drawn, each item once
        // (a view's content item is among its children too).
        function labels(item, found, seen) {
            seen = seen || new Set()
            if (!item || !item.visible || seen.has(item))
                return found
            seen.add(item)
            if (item.text !== undefined && item.text !== "" && (item instanceof Label || item instanceof CopyText))
                found.push(item.text)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                labels(kids[i], found, seen)
            if (item.contentItem && item.contentItem !== item)
                labels(item.contentItem, found, seen)
            return found
        }

        // A letter's persons chosen are written by the forms' thread (`personAct("letter-for")`,
        // review 63 R63-10): the letters read again on its answer, what went wrong said, another
        // asker's answer ignored; nothing written on the window's thread.
        function test_a_letter_s_persons_are_written_off_the_window_s_thread() {
            mock.acts = []
            mock.forHere = 0
            const section = page.section
            let changes = 0
            const counted = () => changes += 1
            section.changed.connect(counted)
            // Driven from the first letter's « Pour… » menu: Léa's tick (review 69 R69-7).
            const forButton = findChild(section, "letterFor")
            verify(forButton !== null && forButton.visible, "« Pour… » offered")
            forButton.clicked()
            const lea = findChild(section, "letterForPerson-p-lea")
            verify(lea !== null)
            tryVerify(() => lea.visible, 2000, "the menu open")
            verify(!lea.checked)
            mouseClick(lea)
            compare(mock.acts.length, 1)
            compare([mock.acts[0].act, mock.acts[0].args.letter, JSON.parse(mock.acts[0].args.persons)], ["letter-for", "l1", ["p-lea"]])
            compare(changes, 0, "read again only on its answer")
            mock.thingWritten("another", JSON.stringify({ kind: "person", act: "letter-for", problem: "elsewhere" }))
            compare(section.problem, "", "another asker's answer")
            mock.thingWritten(mock.acts[0].token, JSON.stringify({ kind: "person", id: "l1", act: "letter-for", problem: "links-unwritten" }))
            compare(section.problem, "links-unwritten")
            compare(changes, 1)
            section.changed.disconnect(counted)
            section.problem = ""
            compare(mock.forHere, 0, "nothing written on the window's thread")
        }

        // A received letter's card opens its sender's contact card, asked by the letter.
        function test_a_letter_s_sender_is_one_press_away() {
            root.senders = []
            const button = findChild(page.section, "senderContact")
            verify(button !== null && button.visible)
            compare(past(button, []), [], "within a phone's width")
            button.clicked()
            compare(root.senders, [{ letter: "l1", tie: "sioul:letter/l1" }])
            compare(page.section.senderOf({ id: "l2", sender: "Example Water", state: "sent" }), null, "one's own letter")
        }

        // A letter's task, its appointment and Done are made by the forms' thread (`datedAct`,
        // `dated::act`): the card shows what it has until the answer, a second press while its act
        // is asked makes nothing more, the answer's problem is said and the letters read again on
        // it alone; another asker's answer is not the section's; nothing on the window's thread.
        function test_a_letter_s_acts_wait_for_their_answer_off_the_window_s_thread() {
            mock.dated = []
            mock.doors = 0
            const section = page.section
            section.problem = ""
            let changes = 0
            const counted = () => changes += 1
            section.changed.connect(counted)
            const task = findChild(section, "letterTask")
            verify(task !== null && task.visible, "the first letter's « task »")
            task.clicked()
            task.clicked()
            compare(mock.dated.length, 1, "one while it is asked")
            compare([mock.dated[0].act, mock.dated[0].args.id], ["letter-task", "l1"])
            compare(changes, 0, "nothing read again before its answer")
            findChild(section, "letterEvent").clicked()
            findChild(section, "letterDone").clicked()
            compare(mock.dated.map(d => d.act), ["letter-task", "letter-event", "letter-done"], "another act of the letter is its own")
            compare(mock.dated[2].args, { id: "l1", project: "" }, "Done with the project chosen")
            mock.thingWritten("another", JSON.stringify({ kind: "dated", act: "letter-task", key: "l1", problem: "elsewhere" }))
            compare(section.problem, "", "another asker's answer")
            compare(changes, 0)
            // Answered late, out of order: each its own.
            mock.thingWritten(mock.dated[1].token, JSON.stringify({ kind: "dated", act: "letter-event", key: "l1", problem: "" }))
            compare(changes, 1)
            mock.thingWritten(mock.dated[0].token, JSON.stringify({ kind: "dated", act: "letter-task", key: "l1", problem: "letters-no-deadline" }))
            compare(section.problem, "letters-no-deadline", "its problem said")
            compare(changes, 2)
            mock.thingWritten(mock.dated[0].token, JSON.stringify({ kind: "dated", act: "letter-task", key: "l1", problem: "again" }))
            compare(section.problem, "letters-no-deadline", "an answer heard once")
            task.clicked()
            compare(mock.dated.length, 4, "asked again once answered")
            mock.thingWritten(mock.dated[2].token, JSON.stringify({ kind: "dated", act: "letter-done", key: "l1", problem: "" }))
            compare(section.problem, "", "done: nothing to say")
            mock.thingWritten(mock.dated[3].token, JSON.stringify({ kind: "dated", act: "letter-task", key: "l1", problem: "" }))
            compare(changes, 4)
            section.changed.disconnect(counted)
            compare(mock.doors, 0, "nothing on the window's thread")
        }

        // Scans chosen on a phone are copied off the window's thread (`actOff` "letters-add"):
        // the reading said on the status line until the answer, which is said then; nothing
        // copied by the window itself.
        function test_scans_chosen_are_copied_off_the_window_s_thread() {
            const asked = []
            mock.actOff = (token, act, json) => asked.push({ token: token, act: act, json: JSON.parse(json) })
            try {
                mock.added = []
                const doc = "content://org.example.cloud.documents/document/7"
                page.section.addFiles([doc], null)
                compare(asked.length, 1)
                compare(asked[0].act, "letters-add")
                compare(asked[0].json.files, [doc])
                compare(mock.status, "import-reading", "the reading said")
                compare(mock.added.length, 0, "nothing copied on the window's thread")
                mock.actedOff(asked[0].token, JSON.stringify({ said: "letters-added" }))
                compare(mock.status, "letters-added")
            } finally {
                mock.actOff = undefined
            }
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
            verify(loader.item.fields.answers.startsWith("sioul:letter/"), "which letter it answers")
            loader.item.close()
            tryVerify(() => !loader.item.opened)
            compare(mock.saved.length, 1, "the reply kept as a draft")
            mock.saved = []
            // « Nouveau ▸ Une lettre à écrire » (NewMenu.qml) calls this: a new letter, no question first.
            page.writeLetter("")
            tryVerify(() => loader.item.opened)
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

        // The letters are read off the window's thread (`ask("letters-view")`): nothing read on
        // it, the page as it was until the answer, then the letters; the old door never called.
        function test_the_letters_are_read_off_the_window_s_thread() {
            const component = Qt.createComponent("../../qml/LettersPage.qml")
            mock.held = true
            mock.lettersDoor = 0
            const asks = mock.lettersAsks
            const fresh = component.createObject(root, { width: 412, height: 891, sioul: mock, theme: testTheme, window: root })
            verify(fresh !== null, component.errorString())
            waitForRendering(fresh)
            verify(mock.lettersAsks > asks, "asked as it opens")
            compare([fresh.loaded, fresh.shown.letters.length], [false, 0], "nothing shown before its answer")
            mock.answered("papers-view ", mock.lettersJson())
            compare(fresh.loaded, false, "another question's answer")
            mock.answered("letters-view ", mock.lettersJson())
            verify(fresh.loaded && fresh.shown.letters.length > 0, "filled in on its answer")
            compare(mock.lettersDoor, 0, "the old door never called")
            mock.held = false
            fresh.destroy()
            wait(0)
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

        // What a letter says is selected and copied (CopyText.qml): its sender alone, without what it is.
        function test_a_letter_s_words_can_be_copied() {
            page.reload()
            waitForRendering(page)
            const sender = findChild(page, "letterSender")
            verify(sender !== null && sender.selectByMouse)
            compare(sender.copied, "Caisse d’allocations familiales de l’Exemple")
            const line = findChild(page, "letterLine")
            verify(line !== null && line.copied === line.text && line.text !== "")
        }

        // The one head (ViewHead.qml): no title, no line on where scans go, no « Ajouter une
        // lettre… » and no question (« Nouveau » has the two ways); scans linked and the
        // folder in ⋮, ⚙ last.
        function test_the_head_has_no_add_button_and_no_question() {
            page.reload()
            waitForRendering(page)
            verify(findChild(page, "lettersHead") !== null)
            verify(findChild(page, "lettersAdd") === null, "no « Ajouter une lettre… »")
            verify(page.addForm === undefined, "no question first")
            compare(labels(page, []).filter(t => t === "ui-letters" || t.startsWith("letters-place")).length, 0, "no title, no line on where scans go")
            const head = findChild(page, "lettersHead")
            compare(head.moreActions.length, 2)
            compare(head.moreActions[0].text, "letters-link")
            compare(head.moreActions[1].text, "letters-open-folder", "the folder set: opened from ⋮")
            // A 1-point border between the folders and the list, which drags (CardEdge.qml).
            const edge = findChild(page, "treeEdge")
            verify(edge !== null && edge.lined)
            compare(edge.keyBase, "pane-width.letters.tree")
        }
    }
}
