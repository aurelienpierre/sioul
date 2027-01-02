// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The Porch's ways to the window's one opener (the unified mailbox's part 2,
// PorchPage.qml), on a stand-in for Sioul and its window: a message tapped
// on the phone's home card opens in the Porch's own reader while the Porch
// shows it, found by its address (this version's card) or its file (an
// older card's), else through the window's opener by its address; a code's
// row opens its message through the opener by its address, its file a
// hint; a declaration's or a DES's money row opens the declaration view at
// its period, any other Budgets. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1100
    height: 800

    Theme {
        id: testTheme
    }

    // Made up: no real address, no real message.
    readonly property string shownKey: "/stand-in/mail/alice/cur/1777000000.U1-1.sioul:2,S"
    readonly property string codeKey: "/stand-in/mail/alice/cur/1777000001.U1-2.sioul:2,S"
    readonly property string porchJson: JSON.stringify({
        open: true, closed: null, summary: "", status: "", all: false,
        right_now: [{ key: root.codeKey, address: "mid:code-1@example.org", title: "Code from Example Bank (verified)", code: "482913", validity: "valid about 10 minutes", warning: null,
                      notice: { id: "mail:alice:00000000000000c1", kind: "mail", who: "Code from Example Bank (verified)", what: "482913, valid about 10 minutes", when: "", readable: true, state: { mark: "new" } } }],
        lanes: [{ key: "people", title: "People", folded: false, counted: true, about: "", rules: [], settings: "", items: [
            { key: root.shownKey, uri: "mid:plan@example.org", account: "alice", sender: "Ana", address: "ana@example.org", trust: "", trust_level: "known", subject: "The plan", date: "", preview: "", reasons: [], attachments: [], screener: false,
              notice: { id: "mail:alice:00000000000000a1", kind: "mail", who: "Ana", what: "The plan", when: "", readable: true, state: { mark: "new" } } }
        ] }]
    })

    QtObject {
        id: mock

        property string porch: root.porchJson
        property string status: ""
        property string overlaps: "[]"
        property string missedView: "[]"
        property string reading: ""

        signal shareWithheldBack(string problem)
        signal sitesChanged()
        signal messageRead(string key, string reading, string invitation)

        function githubInvite() {

            return ""

        }

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        function textArgs(key, args) {
            return key
        }
        function spamCard() {
            return ""
        }
        function settings() {
            return "{}"
        }
        function siteNotices() {
            return "[]"
        }
        function viewFlag(name) {
            return false
        }
        function setViewFlag(name, value) {
        }
        function uriOf(key) {
            return ""
        }
        function shareWithheld() {
            return "[]"
        }
        function bank() {
            return "{}"
        }
        property int noticesRead: 0
        function notices(verb, json) {
            if (verb === "view")
                mock.noticesRead += 1
            return verb === "view" ? JSON.stringify({ sites: [], money: [], letters: [] }) : "{}"
        }
        // A letter row's acts (`datedAct`), answered late by a test; the old synchronous doors counted.
        signal thingWritten(string token, string answer)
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
        function callsView() {
            return JSON.stringify({ lines: [] })
        }
        // Answers made off the window's thread (`ask`, `answered`): given at once here.
        signal answered(string key, string answer)
        // As Rust's `ask_said`: the answer said again a moment later, even when unchanged.
        function askSaid(kind, json) {
            const answer = mock.ask(kind, json)
            Qt.callLater(() => mock.answered(kind + " " + json, answer))
            return answer
        }
        function ask(kind, json) {
            if (kind === "calls-view")
                return callsView()
            if (kind === "phone-messages-view")
                return phoneMessages("view", "{}")
            if (kind === "notices-view")
                return notices("view", "{}")
            // The Porch's cards, asked off the window's thread (implementer 97).
            if (kind === "github-invite")
                return JSON.stringify({ text: githubInvite() })
            if (kind === "topics-card")
                return JSON.stringify({ text: typeof mock.topicsCard === "function" ? mock.topicsCard() : "" })
            if (kind === "spam-card")
                return JSON.stringify({ said: spamCard() })
            if (kind === "share-withheld")
                return shareWithheld()
            return ""
        }
        function phoneMessages(verb, json) {
            return JSON.stringify({ lines: [], notices: [] })
        }
        function lettersFolder() {
            return ""
        }
        function refreshHealth() {
        }
        function openMessage(key) {
        }
        function readMessage(key) {
        }
    }

    // The window, as the Porch sees it: what reaches the opener, and what else opens.
    QtObject {
        id: fakeWindow

        property bool compact: false
        property int page: 0
        function linkLeaves(title) {
        }
        property var moment: ({ sleep: false })
        property var mailAsked: []
        property var opened: []
        property var declarations: []

        function openMail(ref) {
            fakeWindow.mailAsked = fakeWindow.mailAsked.concat([ref])
        }
        function openThing(item) {
            fakeWindow.opened = fakeWindow.opened.concat([item])
        }
        function openDeclaration(anchor) {
            fakeWindow.declarations = fakeWindow.declarations.concat([anchor])
        }
        function copy(text) {
        }
        function linkFrom(source) {
        }
        function openSite(site) {
        }
        function askDose(dose) {
        }
        function joinDevices() {
        }
        function showParameters() {
        }
    }

    PorchPage {
        id: porch

        anchors.fill: parent
        sioul: mock
        theme: testTheme
        window: fakeWindow
    }

    TestCase {
        name: "PorchOpen"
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

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], test, found)
            if (item.contentItem && item.contentItem !== item)
                all(item.contentItem, test, found)
            return found
        }

        function init() {
            fakeWindow.mailAsked = []
            fakeWindow.opened = []
            porch.openKey = ""
            porch.porchText = mock.porch
            // An act asked by a test and never answered there keeps the Porch: none carried over.
            porch.letterPending = ({})
        }

        // A letter row's task, appointment and Done are made by the forms' thread (`datedAct`,
        // `dated::act`): nothing on the window's thread, a second press while its act is asked makes
        // nothing more, the Porch read again on the answer alone, its problem said in the status
        // line; another asker's answer is not the Porch's.
        function test_a_letter_row_s_acts_wait_for_their_answer_once() {
            mock.dated = []
            mock.doors = 0
            mock.status = ""
            const letter = { id: "l1", task: "", project: "home" }
            const read = mock.noticesRead
            porch.letterAct("task", letter)
            porch.letterAct("task", letter)
            compare(mock.dated.length, 1, "one while it is asked")
            compare([mock.dated[0].act, mock.dated[0].args.id], ["letter-task", "l1"])
            porch.letterAct("event", letter)
            porch.letterAct("done", letter)
            compare(mock.dated.map(d => d.act), ["letter-task", "letter-event", "letter-done"])
            compare(mock.dated[2].args, { id: "l1", project: "home" }, "Done with its project")
            compare(mock.noticesRead, read, "nothing read again before an answer")
            mock.thingWritten("another", JSON.stringify({ kind: "dated", act: "letter-task", key: "l1", problem: "elsewhere" }))
            compare(mock.status, "", "another asker's answer")
            mock.thingWritten(mock.dated[0].token, JSON.stringify({ kind: "dated", act: "letter-task", key: "l1", problem: "letters-no-deadline" }))
            compare(mock.status, "letters-no-deadline", "its problem said")
            tryVerify(() => mock.noticesRead > read, 2000, "the Porch read again")
            mock.status = ""
            mock.thingWritten(mock.dated[1].token, JSON.stringify({ kind: "dated", act: "letter-event", key: "l1", problem: "" }))
            mock.thingWritten(mock.dated[2].token, JSON.stringify({ kind: "dated", act: "letter-done", key: "l1", problem: "" }))
            compare(mock.status, "", "done: nothing said")
            porch.letterAct("task", letter)
            compare(mock.dated.length, 4, "asked again once answered")
            compare(mock.doors, 0, "nothing on the window's thread")
        }

        // This version's card, by the address of a message the Porch shows: its own reader.
        function test_the_home_card_s_message_shown_here_opens_here() {
            porch.openCardMessage("mid:plan@example.org", "")
            compare(porch.openKey, root.shownKey, "the Porch's reader, by its address")
            compare(fakeWindow.mailAsked.length, 0, "never the opener")
        }

        // An older card (4d81220's), by its file: its own reader too.
        function test_an_older_card_s_file_opens_here() {
            porch.openCardMessage("", root.shownKey)
            compare(porch.openKey, root.shownKey)
            compare(fakeWindow.mailAsked.length, 0)
        }

        // A message the Porch no longer shows (filed, moved, read on another device): the
        // window's one opener, by its address, never by a path alone.
        function test_a_message_not_shown_here_goes_to_the_opener() {
            porch.openCardMessage("mid:filed@example.org", "")
            compare(porch.openKey, "")
            compare(JSON.stringify(fakeWindow.mailAsked), JSON.stringify([{ address: "mid:filed@example.org", file: "" }]))
            compare(fakeWindow.opened.length, 0, "never openThing's path")
        }

        // Asked before the Porch is read: opened once it is.
        function test_a_card_asked_before_the_porch_is_read_waits_for_it() {
            porch.porchText = ""
            porch.openCardMessage("mid:plan@example.org", "")
            compare(fakeWindow.mailAsked.length, 0)
            porch.porchText = mock.porch
            compare(JSON.stringify(fakeWindow.mailAsked), "[]", "never the opener")
            compare(porch.openKey, root.shownKey)
        }

        // Let go after a while unseen (PageKeeper.qml): the message open given back once the Porch
        // made again is read, while it still shows it; never through the opener, never another.
        function test_the_message_open_comes_back_once_the_porch_is_read() {
            porch.openKey = root.shownKey
            const state = porch.keptState()
            compare(state, { open: root.shownKey })
            porch.openKey = ""
            compare(porch.keptState(), null, "nothing open: nothing given")
            porch.porchText = ""
            porch.restoreState(state)
            compare(porch.openKey, "", "waits for the Porch")
            porch.porchText = mock.porch
            compare(porch.openKey, root.shownKey, "opened once it is read")
            porch.openKey = ""
            porch.restoreState({ open: "/stand-in/mail/alice/cur/gone" })
            compare(porch.openKey, "", "no longer shown: nothing opens")
            compare(fakeWindow.mailAsked.length, 0, "never the opener")
            // The acts on the last view kept wait to be said: the page is kept meanwhile.
            verify(!porch.keepMade())
            porch.held = [{ verb: "read", ids: ["mail:alice:00000000000000a1"] }]
            verify(porch.keepMade(), "an act held keeps the page")
            porch.held = []
        }

        // Made again, the Porch is asked another message before it is read (the home-screen card):
        // that message wins over the one it had open; Back meanwhile opens nothing either.
        function test_a_card_asked_after_the_porch_is_made_again_wins() {
            const other = "/stand-in/mail/alice/cur/1777000009.U1-9.sioul:2,S"
            porch.porchText = ""
            porch.restoreState({ open: root.shownKey })
            compare(porch.keptOpen, root.shownKey, "waits for the Porch")
            porch.openCardMessage("mid:other@example.org", other)
            compare(porch.keptOpen, "", "the card's ask clears it")
            porch.porchText = mock.porch
            compare(porch.openKey, "", "the message kept does not open")
            compare(JSON.stringify(fakeWindow.mailAsked), JSON.stringify([{ address: "mid:other@example.org", file: other }]), "the card's message, through the opener")
            porch.porchText = ""
            porch.restoreState({ open: root.shownKey })
            porch.back()
            porch.porchText = mock.porch
            compare(porch.openKey, "", "Back: nothing opens")
        }

        // A reply to a phone's message, open or half-written, keeps the Porch: its words live in the
        // section's `drafts`, whose fields are made again each minute (PhoneMessagesSection.qml).
        function test_a_reply_half_written_keeps_the_porch() {
            const section = all(porch, c => c.drafts !== undefined && c.replyingTo !== undefined && c.lineRows !== undefined)[0]
            verify(section !== undefined, "the phone's messages")
            verify(!porch.keepMade(), "nothing held")
            section.replyingTo = "line-1"
            verify(porch.keepMade(), "a reply box open")
            section.drafts["line-1"] = "See you at"
            section.replyingTo = ""
            verify(porch.keepMade(), "words left in a reply")
            section.drafts["line-1"] = ""
            verify(!porch.keepMade(), "the words taken back")
            // Acts asked and not answered: « Put them back », a letter's act.
            porch.puttingBack = "notes"
            verify(porch.keepMade(), "« Put them back » waiting")
            porch.puttingBack = ""
            porch.letterPending = { "letter-done l1 1": "letter-done l1" }
            verify(porch.keepMade(), "a letter's act waiting")
            porch.letterPending = ({})
            verify(!porch.keepMade())
        }

        // A code's row: its message through the opener, by its address, its file a hint.
        function test_a_code_s_row_opens_its_message_by_its_address() {
            // The same row reached by two ways (an item's children and its contentItem): once.
            const rows = all(porch, c => c.notice !== undefined && c.notice !== null && c.notice.id === "mail:alice:00000000000000c1" && typeof c.opened === "function").filter((c, i, found) => found.indexOf(c) === i)
            compare(rows.length, 1, "one code's row")
            rows[0].opened()
            compare(JSON.stringify(fakeWindow.mailAsked), JSON.stringify([{ address: "mid:code-1@example.org", file: root.codeKey }]))
        }

        // A declaration's or a DES's money row: the declaration view at its period; any other money row, Budgets.
        function test_a_declaration_s_row_opens_the_declaration_view() {
            fakeWindow.declarations = []
            fakeWindow.page = 0
            porch.openMoney({ declaration: "2026-10-01" })
            compare(fakeWindow.declarations, ["2026-10-01"])
            porch.openMoney({ amount: "€40" })
            compare(fakeWindow.page, 9)
        }
    }
}
