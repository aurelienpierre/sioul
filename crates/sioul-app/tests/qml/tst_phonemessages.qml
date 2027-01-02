// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The phone's messages on a computer's Porch (PhoneMessagesSection.qml) and
// the phone's tab for them (PhoneMessagesSetup.qml), on a stand-in for
// Sioul. What travels and when a line shows are tested in sioul-core
// (phonemsgs.rs, notices.rs) and sioul-sync (share.rs); here the window's
// side: each line a row (NoticeRow.qml), who, the newest words and the
// earlier under it, Text back only for a text from a number, Dismiss and
// Mark read handed to the Porch's words (their ten seconds to undo are the
// Porch's: tst_porchsections.qml), the part's switch and an app's choice
// handed to Rust; a reply: Reply first, its box and Send (through the
// notification's own Reply, or as a text of Sioul's own), your reply under
// their messages with Take back while it waits, "Reply on your phone" once
// it went, Mark as read in the line's menu after its warning, the phone's
// "Answer from your computers". Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 1200

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        // What the window asked, in order: [verb, args].
        property var asked: []
        property var seen: []
        property bool partOn: false
        property string pharmacy: "off"
        property bool answers: true
        property bool askHere: false
        property var waiting: []
        property var flags: ({})
        // Made up: no real person, fiction numbers only.
        property var lines: []
        // Texts not read yet (texts.rs, `notices`): their phone notifications folded into them in Rust.
        property var notices: []
        property string openedTexts: ""
        function textArgs(key, json) {
            const a = JSON.parse(json)
            return key + ": " + a.sent + ", " + a.late
        }
        // A row's notice, as Rust gives it with each line (`notices::Notice`).
        function noticed(line, who, what, when) {
            return Object.assign({ notice: { id: "phone:1b4e:" + line.ids[0], kind: "phone", who: who, what: what, when: when, readable: true, state: { mark: "new", at: 0, device: "" } } }, line)
        }
        readonly property var plain: [
            mock.noticed({ ids: ["1-a"], head: "While you slept, Dr Elena Varga wrote:", said: [{ time: "22:58", from: "", text: "Bonsoir." }, { time: "23:10", from: "", text: "Could you call me back tomorrow morning?" }], note: "", number: "04 65 71 47 70", dial: "+33465714770", known: true, texted: true, code: false },
                         "Dr Elena Varga", "Could you call me back tomorrow morning?", "Tue 3 Nov 23:10"),
            mock.noticed({ ids: ["2-b"], head: "A code came from My Bank at 11:05. It stays on your phone.", said: [], note: "", number: "", dial: "", known: false, texted: false, code: true },
                         "My Bank", "phonemsgs-code-row", "Wed 4 Nov 11:05"),
            mock.noticed({ ids: ["3-c"], head: "In your leisure time, Sam wrote on Signal:", said: [{ time: "13:02", from: "", text: "" }], note: "Their words stay on your phone: Signal sends who and when only.", number: "", dial: "", known: false, texted: false, code: false, app: "Signal" },
                         "Sam", "phonemsgs-no-words", "Wed 4 Nov 13:02")
        ]
        // The same with what each offers a reply from this computer (replies.rs's `Answer`).
        function answer(line, offered, texts, mine) {
            return { phone: "1b4e28ba-2fa1-11d2-883f-0016d3cca427", notice: "0123456789abcdef", app: "org.thoughtcrime.securesms", label: "Signal", line: line, offered: offered, read: offered && !texts, texts: texts,
                     placeholder: "Reply to Alice on Signal…", note: "Replying marks the conversation read in Signal.", read_item: "Mark as read in Signal", read_warning: "Signal may tell them that you read it.",
                     on_phone: "Reply on your phone.", limit: texts ? 1600 : 2000, mine: mine }
        }
        readonly property var answered: [
            mock.noticed({ ids: ["4-d"], head: "Alice wrote on Signal:", said: [{ time: "14:01", from: "", text: "Tu passes ?" }], note: "", number: "", dial: "", known: false, texted: false, code: false, who: "Alice",
              answer: mock.answer("4-d", true, false, [{ key: "k0", time: "14:02", text: "J'arrive.", said: "Waiting for your phone.", waiting: true, again: false, texts: false },
                                                         { key: "k9", time: "14:03", text: "Oui, j'arrive.", said: "Not sent: the same words are already on their way to this conversation.", waiting: false, again: true, texts: false }]) }, "Alice", "Tu passes ?", "14:01"),
            mock.noticed({ ids: ["5-e"], head: "Bob wrote on Signal:", said: [{ time: "14:03", from: "", text: "Merci." }], note: "", number: "", dial: "", known: false, texted: false, code: false, who: "Bob", answer: mock.answer("5-e", false, false, []) }, "Bob", "Merci.", "14:03"),
            mock.noticed({ ids: ["6-f"], head: "Dr Elena Varga wrote:", said: [{ time: "14:04", from: "", text: "Rappelez-moi." }], note: "", number: "04 65 71 47 70", dial: "+33465714770", known: true, texted: true, code: false, who: "Dr Elena Varga", answer: mock.answer("6-f", true, true, []) }, "Dr Elena Varga", "Rappelez-moi.", "14:04")
        ]

        signal porchChanged()

        // Add ▸ on a text's row: the one table's entries for a text, two of them here.
        function addOffers(source) {
            return JSON.parse(source).kind === "text" ? JSON.stringify([{ kind: "task", uses: "text", words: "add-task" }, { kind: "contact", uses: "number", words: "add-contact-number" }]) : "[]"
        }
        function text(key) {
            return ({ "notice-dismiss": "Dismiss", "notice-read": "Mark read", "calls-text-back": "Text back", "calls-call-back": "Call back", "ui-undo": "Undo", "phonemsgs-title": "From your phone", "replies-you": "You" })[key] || key
        }
        function viewFlag(flag) {
            return mock.flags[flag] === true
        }
        function setViewFlag(flag, on) {
            const flags = Object.assign({}, mock.flags)
            flags[flag] = on
            mock.flags = flags
        }
        function texts(verb, json) {
            mock.asked = mock.asked.concat([["texts:" + verb, JSON.parse(json)]])
            return JSON.stringify({ said: "", key: "t1", shared: true })
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        // Answers made off the window's thread (`ask`, `answered`): given at once here.
        signal answered(string key, string answer)
        // Sioul's acts made off the window's thread (`actOff`, answered by `actedOff`): set
        // by a test to a function that keeps what was asked; unset, the old doors answer at once.
        property var actOff: undefined
        signal actedOff(string token, string answer)
        function ask(kind, json) {
            if (kind === "phone-messages-view")
                return phoneMessages("view", "{}")
            return ""
        }
        function phoneMessages(verb, json) {
            const args = JSON.parse(json)
            mock.asked = mock.asked.concat([[verb, args]])
            if (verb === "view")
                return JSON.stringify({ lines: mock.lines, links: { tel: true, sms: true }, notices: mock.notices })
            if (verb === "reply")
                return JSON.stringify(args.words === "refused" ? { said: "Not sent: it has no words." } : { key: "k1", said: "", shared: true })
            if (verb === "take-back") {
                // As Rust says it at once (replies.rs, `state_of`): taking it back, no Take back again.
                mock.lines = mock.lines.map(l => !l.answer ? l : Object.assign({}, l, { answer: Object.assign({}, l.answer, {
                    mine: l.answer.mine.map(m => m.key !== args.key ? m : Object.assign({}, m, { said: "Taking it back: your phone will not send it, unless it has taken it already.", waiting: false })) }) }))
                return JSON.stringify({ said: "", shared: true, at: 0 })
            }
            if (verb === "set" && args.key === "answers.foundation.e.message")
                mock.answers = args.value === true
            if (verb === "part")
                mock.partOn = args.on
            if (verb === "ask")
                mock.askHere = args.on
            if (verb === "answer")
                mock.waiting = []
            if (verb === "set")
                mock.pharmacy = args.value
            return JSON.stringify({
                android: true,
                sharing: true,
                said: "",
                ask: { key: "ask", kind: "bool", label: "Ask me here first", help: "", value: mock.askHere, choices: [] },
                asked: mock.waiting,
                part: { key: "part", kind: "bool", label: "Messages from your phone", help: "", value: mock.partOn, choices: [] },
                apps: [{ key: "app.foundation.e.message", kind: "choice", label: "Message", help: "The phone's SMS app", value: "words", choices: [{ value: "off", label: "Not on your computers" }, { value: "who", label: "Who and when" }, { value: "words", label: "Who, when and the words" }] },
                       { key: "answers.foundation.e.message", kind: "bool", label: "Answer from your computers", help: "", value: mock.answers, choices: [] }]
            })
        }
    }

    // The Porch, as the section sees it: the rows still new, and its words on them.
    QtObject {
        id: porchStand

        // Rows on one line: a computer's wide Porch.
        property bool narrowRows: false
        property var said: []
        property var gone: ({})

        function keepPlace(change) {
            change()
        }
        function newOnes(rows) {
            return (rows || []).filter(r => porchStand.gone[r.notice.id] !== true)
        }
        function say(verb, row) {
            porchStand.said = porchStand.said.concat([[verb, row.ids, row.targets || []]])
            const next = Object.assign({}, porchStand.gone)
            next[row.notice.id] = true
            porchStand.gone = next
        }
    }

    QtObject {
        id: stand

        property var senders: []
        function openSender(who) {
            stand.senders = stand.senders.concat([who])
        }

        property var now: 0
        property bool compact: false

        property var linked: []
        property var added: []

        function openTexts(id) {
            mock.openedTexts = id
            mock.notices = []
        }
        function linkFrom(source) {
            stand.linked = stand.linked.concat([source])
        }
        function addLinked(kind, source) {
            stand.added = stand.added.concat([[kind, source]])
        }
    }

    Column {
        width: root.width - 32
        x: 16
        spacing: 12

        PhoneMessagesSection {
            id: section

            width: parent.width
            sioul: mock
            theme: testTheme
            window: stand
            porch: porchStand
        }
        PhoneMessagesSetup {
            id: setup

            width: parent.width
            sioul: mock
            theme: testTheme
        }
    }

    TextField {
        id: elsewhere

        anchors.bottom: parent.bottom
    }

    TestCase {
        name: "PhoneMessages"
        when: windowShown

        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const children = item.children || []
            for (let i = 0; i < children.length; ++i)
                walk(children[i], test, found)
            if (item.contentItem && item.contentItem !== item && children.indexOf(item.contentItem) < 0)
                walk(item.contentItem, test, found)
            return found
        }
        function labels(under, text) {
            return walk(under, i => i.visible && i.text === text && i.clicked === undefined, [])
        }
        function buttons(under, text) {
            return walk(under, i => i.visible && i.text === text && i.clicked !== undefined, [])
        }

        function init() {
            mock.notices = []
            mock.openedTexts = ""
            mock.asked = []
            porchStand.said = []
            porchStand.gone = {}
            mock.flags = {}
            mock.lines = mock.plain
            section.replyingTo = ""
            section.drafts = {}
            section.reload()
            wait(50)
        }
        function replying(lines) {
            mock.lines = lines
            section.reload()
            wait(50)
        }
        function box() {
            return walk(section, i => i.visible && i.objectName === "replyWords", [])[0]
        }
        function last(verb) {
            const all = mock.asked.filter(a => a[0] === verb)
            return all.length > 0 ? all[all.length - 1][1] : null
        }
        function popups(text) {
            return walk(root.Window.window ? root.Window.window.contentItem : root, i => i.visible && i.text === text && (i.clicked !== undefined || i.triggered !== undefined), [])
        }

        // A reply half typed as the rows come again: the cursor where it was; gone to
        // another field, the keyboard stays there; the same rows again make nothing anew.
        function test_a_reply_being_typed_keeps_its_cursor() {
            const answer = { phone: "p1", notice: "1-a", app: "org.example.chat", label: "Reply", line: "", offered: true, read: false, texts: false, placeholder: "Reply", note: "", read_item: "", read_warning: "", on_phone: "", limit: 500, mine: [] }
            replying([Object.assign({}, mock.plain[0], { answer: answer })])
            const key = mock.lines[0].ids[0]
            section.replyingTo = key
            const words = box()
            words.forceActiveFocus()
            words.text = "See you there"
            words.cursorPosition = 4
            section.reload()
            verify(box() === words, "the same rows: nothing made anew")
            replying([Object.assign({}, mock.plain[0], { answer: answer, note: "Another" })])
            const again = box()
            verify(again === words, "its row changed: the box typed in stays, and a phone's keyboard with it")
            compare(again.text, "See you there")
            compare(again.cursorPosition, 4)
            verify(again.activeFocus)
            elsewhere.forceActiveFocus()
            wait(20)
            replying([Object.assign({}, mock.plain[0], { answer: answer, note: "A third" })])
            verify(box() === again)
            verify(elsewhere.activeFocus, "not taken back by the reply")
            compare(box().text, "See you there")
        }

        // A text the Texts page holds: one row, opening its conversation there;
        // Mark read hands its conversation to the Porch's words (23 October 2026).
        function test_a_text_is_one_row_opening_texts() {
            mock.lines = []
            mock.notices = [{ conversation: "+33465714770", ids: ["text:p1:7:sms-1@1"], targets: ["+33465714770"], notice: { id: "text:p1:7:sms-1@1", kind: "text", who: "Dr Elena Varga", what: "Rappelez-moi.", when: "14:04", readable: true, state: { mark: "new" } }, count: 1 }]
            section.reload()
            wait(50)
            verify(section.visible, "shown for the text alone")
            const rows = walk(section, i => i.visible && i.objectName === "textNotice", [])
            compare(rows.length, 1)
            compare(labels(rows[0], "Rappelez-moi.").length, 1, "its first words")
            mouseClick(rows[0], 4, 4)
            compare(mock.openedTexts, "+33465714770")
            const read = walk(rows[0], i => i.visible && i.objectName === "readButton", [])
            compare(read.length, 1, "Mark read beside it")
            mouseClick(read[0])
            compare(JSON.stringify(porchStand.said), JSON.stringify([["read", ["text:p1:7:sms-1@1"], ["+33465714770"]]]))
            wait(50)
            compare(walk(section, i => i.visible && i.objectName === "textNotice", []).length, 0, "read: gone")
        }

        // A text's row is an object as a message's is (docs/texts.md, "A text is an
        // object"): its menu makes something new from its newest text (Add ▸, the
        // table's entries for a text) and ties that text to what exists (Link to…);
        // a row with no text's address (an older Sioul's) offers neither.
        function test_a_text_s_row_makes_things_from_its_newest_text() {
            const address = "sioul:text/00000000000000000000000000000007"
            mock.lines = []
            stand.linked = []
            stand.added = []
            stand.senders = []
            mock.notices = [{ conversation: "+33465714770", address: address, who: "Dr Elena Varga", ids: ["text:p1:7:sms-1@1"], targets: ["+33465714770"], notice: { id: "text:p1:7:sms-1@1", kind: "text", who: "Dr Elena Varga", what: "Rappelez-moi.", when: "14:04", readable: true, state: { mark: "new" } }, count: 1 }]
            section.reload()
            wait(50)
            const row = walk(section, i => i.visible && i.objectName === "textNotice", [])[0]
            compare(row.source.uri, address)
            row.showMenu(null)
            let link = null
            tryVerify(() => (link = walk(root.Window.window.contentItem, i => i.objectName === "act:link" && i.triggered !== undefined, [])[0] || null) !== null)
            const menu = link.menu
            const added = []
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (item && item.subMenu)
                    for (let j = 0; j < item.subMenu.count; ++j)
                        added.push(item.subMenu.itemAt(j))
            }
            compare(added.map(a => a.objectName), ["add:task", "add:contact"])
            added[0].triggered()
            compare(stand.added.length, 1)
            compare(stand.added[0][0], "task")
            compare(stand.added[0][1].uri, address)
            menu.close()
            // Whoever wrote it: their contact card, or where to put them, by the text (SenderCard.qml).
            row.showMenu(null)
            wait(50)
            let card = null
            for (let i = 0; i < menu.count; ++i)
                if (menu.itemAt(i) && menu.itemAt(i).text === "sender-contact")
                    card = menu.itemAt(i)
            verify(card !== null, "Contact card, in its menu")
            card.triggered()
            compare(stand.senders, [{ text: address, tie: address }])
            menu.close()
            row.showMenu(null)
            wait(50)
            link.triggered()
            compare(stand.linked.length, 1)
            compare(stand.linked[0].uri, address)
            compare(stand.linked[0].kind, "text")
            menu.close()
            // An older Sioul's row, with no address: nothing made from it.
            mock.notices = [Object.assign({}, mock.notices[0], { address: "" })]
            section.reload()
            wait(50)
            compare(walk(section, i => i.visible && i.objectName === "textNotice", [])[0].source, null)
        }

        // A text that reached the phone 5 minutes or more after it was sent: its
        // row comes on arrival, and says when it was sent (27 October 2026).
        function test_a_late_text_s_row_says_when_it_was_sent() {
            mock.lines = []
            mock.notices = [
                { conversation: "+33465714770", ids: ["t1"], notice: { id: "t1", kind: "text", who: "Dr Elena Varga", what: "À demain, 10 h.", when: "01:55", readable: true, state: { mark: "new" } }, sent: "22:10", late: "3 h 45" },
                { conversation: "+33199001234", ids: ["t2"], notice: { id: "t2", kind: "text", who: "01 99 00 12 34", what: "Bien reçu.", when: "02:05", readable: true, state: { mark: "new" } }, sent: "", late: "" }
            ]
            section.reload()
            wait(50)
            compare(labels(section, "texts-notice-late: 22:10, 3 h 45").length, 1)
            compare(walk(section, i => i.visible && i.objectName === "textNotice", []).length, 2)
        }

        function test_lines_and_their_messages() {
            compare(labels(section, "Dr Elena Varga").length, 1, "who")
            compare(labels(section, "Could you call me back tomorrow morning?").length, 1, "the newest words on the row")
            compare(labels(section, "Bonsoir.").length, 1, "the earlier under it")
            compare(labels(section, "My Bank").length, 1, "a code's row: who sent it")
            compare(labels(section, "phonemsgs-code-row").length, 1, "that a code came, never the code")
            compare(labels(section, "Their words stay on your phone: Signal sends who and when only.").length, 1)
            // A text from a number: Text back its main action, on its row only.
            compare(buttons(section, "Text back").length, 1)
            compare(walk(section, i => i.visible && i.objectName === "dismissButton", []).length, 3, "Dismiss on every row")
        }

        function test_dismiss_and_mark_read_go_to_the_porch_s_words() {
            const dismiss = walk(section, i => i.visible && i.objectName === "dismissButton", [])
            mouseClick(dismiss[0])
            compare(JSON.stringify(porchStand.said[0]), JSON.stringify(["dismiss", ["1-a"], []]))
            wait(50)
            compare(labels(section, "Dr Elena Varga").length, 0, "gone at once")
            const read = walk(section, i => i.visible && i.objectName === "readButton", [])
            verify(read.length > 0)
            mouseClick(read[0])
            compare(porchStand.said[1][0], "read")
            compare(mock.asked.filter(a => a[0] === "seen" || a[0] === "unseen").length, 0, "no Seen of their own any more")
        }

        // Reply first, in place of Text back for a text; through the notification's
        // own Reply: the box, its words and the line answered handed to Rust.
        function test_a_reply_goes_through_the_notification_s_own_reply() {
            replying(mock.answered)
            compare(buttons(section, "replies-reply").length, 2, "offered, and the text")
            compare(buttons(section, "Text back").length, 0, "Reply takes its place")
            verify(box() === undefined, "no box before Reply")
            mouseClick(buttons(section, "replies-reply")[0])
            wait(50)
            const words = box()
            verify(words !== undefined, "the box under the line")
            compare(words.placeholderText, "Reply to Alice on Signal…")
            verify(labels(section, "Replying marks the conversation read in Signal.").length === 1, "said the first time")
            words.text = "J'arrive dans dix minutes."
            mouseClick(buttons(section, "replies-send")[0])
            wait(50)
            const sent = last("reply")
            compare([sent.verb, sent.notice, sent.app, sent.line, sent.words, sent.phone], ["reply", "0123456789abcdef", "org.thoughtcrime.securesms", "4-d", "J'arrive dans dix minutes.", "1b4e28ba-2fa1-11d2-883f-0016d3cca427"])
            verify(mock.viewFlag("replies-note-org.thoughtcrime.securesms"), "said once")
            verify(box() === undefined, "closed once sent")
            // What refused it is said in the box, the words kept.
            mouseClick(buttons(section, "replies-reply")[0])
            wait(50)
            box().text = "refused"
            mouseClick(buttons(section, "replies-send")[0])
            wait(50)
            verify(labels(section, "Not sent: it has no words.").length === 1)
            compare(box().text, "refused")
        }

        // A text from a number, where this computer reads texts: one of Sioul's own texts.
        function test_a_text_goes_as_a_text() {
            replying(mock.answered)
            mouseClick(buttons(section, "replies-reply")[1])
            wait(50)
            box().text = "Je vous rappelle à midi."
            mouseClick(buttons(section, "replies-send")[0])
            wait(50)
            const sent = last("texts:send")
            compare([sent.to, sent.body, sent.phone], ["+33465714770", "Je vous rappelle à midi.", "1b4e28ba-2fa1-11d2-883f-0016d3cca427"], "from the phone it came to")
            compare(last("reply"), null, "not through the notification")
        }

        // Your reply under their messages, its state in words, Take back while it waits;
        // a notification gone: Reply on your phone.
        function test_your_reply_shows_and_waits_and_gone_says_reply_on_your_phone() {
            replying(mock.answered)
            compare(labels(section, "You · J'arrive.").length, 1)
            compare(labels(section, "Waiting for your phone.").length, 1)
            mouseClick(buttons(section, "replies-take-back")[0])
            compare(last("take-back").key, "k0")
            wait(50)
            compare(labels(section, "Taking it back: your phone will not send it, unless it has taken it already.").length, 1, "said at once")
            compare(buttons(section, "replies-take-back").length, 0, "no Take back again")
            compare(labels(section, "Reply on your phone.").length, 1, "Bob's notification gone")
        }

        // Send again goes through the conversation's notification now, the answer's, never the refused reply's
        // own, which its app may have replaced; the phone finds the first, on its way, through any notification
        // of the conversation (review of 18 October 2026, L-2).
        function test_send_again_goes_through_the_notification_now() {
            replying(mock.answered)
            const again = buttons(section, "replies-send-again")
            compare(again.length, 1)
            mouseClick(again[0])
            const sent = last("reply")
            const answer = mock.answered[0].answer
            compare([sent.notice, sent.line, sent.again, sent.words], [answer.notice, answer.line, "k9", "Oui, j'arrive."])
        }

        // Mark as read in the line's menu, its warning first.
        function test_mark_as_read_after_its_warning() {
            replying(mock.answered)
            const more = walk(section, i => i.visible && i.Accessible.name === "ui-more", [])
            verify(more.length > 0)
            mouseClick(more[0])
            wait(100)
            const item = popups("Mark as read in Signal")
            verify(item.length === 1, "in the menu")
            item[0].triggered()
            wait(100)
            verify(walk(root.Window.window.contentItem, i => i.visible && i.text === "Signal may tell them that you read it.", []).length > 0, "its warning")
            const confirm = popups("replies-read-confirm")
            verify(confirm.length > 0)
            mouseClick(confirm[0])
            wait(50)
            const read = last("reply")
            compare([read.verb, read.notice, read.words], ["read", "0123456789abcdef", ""])
        }

        // A reply goes off the window's thread (`actOff`): its box waits with its words, a second
        // press sends nothing more; refused, the words stay and the box says why; taken, it closes.
        function test_a_reply_waits_for_its_answer_with_its_words() {
            const asked = []
            mock.actOff = (token, act, json) => asked.push({ token: token, act: act, json: JSON.parse(json) })
            try {
                const answered = Object.assign({}, mock.plain[0], { answer: { phone: "p1", notice: "n1", app: "org.signal", label: "Signal", line: "l1", offered: true, read: false, texts: false, placeholder: "Reply", note: "", on_phone: "", limit: 2000, mine: [] } })
                replying([answered])
                section.replyingTo = answered.ids[0]
                tryVerify(() => box() !== undefined)
                box().text = "On my way"
                const send = () => buttons(section, "replies-send")[0]
                send().clicked()
                compare(asked.length, 1)
                compare([asked[0].act, asked[0].json.verb, asked[0].json.args.words], ["phone-messages", "reply", "On my way"])
                verify(box().readOnly && !send().enabled, "the box waits")
                compare(box().text, "On my way")
                section.send({ key: answered.ids[0], answer: answered.answer, modelData: answered }, "On my way")
                compare(asked.length, 1, "one reply")
                mock.actedOff(asked[0].token, JSON.stringify({ said: "Not sent." }))
                verify(!box().readOnly && box().text === "On my way", "refused: the words stay")
                compare(labels(section, "Not sent.").length, 1)
                send().clicked()
                compare(asked.length, 2)
                compare(labels(section, "Not sent.").length, 0)
                mock.actedOff(asked[1].token, JSON.stringify({ key: "k1", said: "" }))
                compare(section.replyingTo, "")
                compare(section.drafts[answered.ids[0]], "")
            } finally {
                mock.actOff = undefined
            }
        }

        // The phone's tab reads and writes its choices off the window's thread (`actOff`
        // "phone-messages"): nothing written by the window itself; the answer shows the tab again.
        function test_the_phone_s_tab_asks_off_the_window_s_thread() {
            const asked = []
            mock.actOff = (token, act, json) => asked.push({ token: token, act: act, json: JSON.parse(json) })
            try {
                const before = mock.asked.length
                mock.pharmacy = "words"
                setup.act("set", { key: "app.foundation.e.message", value: "off" })
                compare(asked.length, 1)
                compare(asked[0].act, "phone-messages")
                compare(asked[0].json.verb, "set")
                compare(asked[0].json.args, { key: "app.foundation.e.message", value: "off" })
                compare(mock.asked.length, before, "nothing asked on the window's thread")
                compare(mock.pharmacy, "words", "nothing written yet")
                const tab = JSON.parse(mock.phoneMessages("setup", "{}"))
                tab.said = "Asked."
                mock.actedOff(asked[0].token, JSON.stringify(tab))
                compare(setup.said, "Asked.")
            } finally {
                mock.actOff = undefined
            }
        }

        function test_the_phone_s_tab_hands_its_choices_to_rust() {
            const rows = walk(setup, i => i.visible && i.setting !== undefined && i.save !== undefined, [])
            const part = rows.filter(r => r.setting.key === "part")[0]
            const app = rows.filter(r => r.setting.key === "app.foundation.e.message")[0]
            verify(part && app)
            part.save("part", true, part.setting.value)
            verify(mock.partOn)
            compare(mock.asked[mock.asked.length - 1][0], "part")
            app.save("app.foundation.e.message", "off", app.setting.value)
            compare(mock.pharmacy, "off")
            compare(mock.asked[mock.asked.length - 1][1].key, "app.foundation.e.message")
            // "Answer from your computers", under the app.
            const answers = walk(setup, i => i.visible && i.setting !== undefined && i.save !== undefined && i.setting.key === "answers.foundation.e.message", [])[0]
            verify(answers)
            answers.save("answers.foundation.e.message", false, true)
            verify(!mock.answers)
        }

        // "Ask me here first": the switch, then what another device asks, answered as it was shown.
        function test_what_another_device_asks_is_answered_on_the_phone() {
            const last = () => mock.asked[mock.asked.length - 1]
            const waits = () => buttons(setup, "phonemsgs-setup-accept")
            compare(waits().length, 0)
            const row = walk(setup, i => i.visible && i.setting !== undefined && i.save !== undefined && i.setting.key === "ask", [])[0]
            verify(row)
            row.save("ask", true, false)
            verify(mock.askHere)
            for (const yes of [true, false]) {
                mock.waiting = [{ package: "org.signal", name: "Signal", send: "words", answers: true, line: "Signal: Who, when and the words" }]
                setup.act("setup", {})
                compare(labels(setup, "Signal: Who, when and the words").length, 1)
                const button = yes ? waits()[0] : buttons(setup, "phonemsgs-setup-decline")[0]
                verify(button && button.width > 0)
                button.clicked()
                compare(last()[0], "answer")
                compare([last()[1].yes, last()[1].asked.package, last()[1].asked.send], [yes, "org.signal", "words"])
                compare(waits().length, 0)
            }
        }
    }
}
