// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The texts and the other apps' notifications your phone brought, rows of
// the Porch's "From your phone" on a computer (docs/porch.md, "From your
// phone"; docs/android.md, "Messages on your computers"): for the apps you
// chose there, once the phone let them through and while their sender may
// reach you; never counted, no badge, never a notification here. A text
// the Texts page holds is one row, opening it there. Another app's is a row
// per conversation and part of the day: who, the newest words (or "a
// picture", or only who and when; a code said, never shown), when, the
// earlier ones under it. Its main action replies, through the
// notification's own Reply on your phone while the phone says it works
// (replies.rs; a text from a number goes as one of Sioul's own texts where
// this computer reads them), your reply then under their messages with its
// state in words, Take back while it waits; else text back or call back
// (the system's app for such links, KDE Connect handing them to your phone;
// else copy the number). Mark read and Dismiss act at once on every device,
// with ten seconds to undo; neither touches the phone's notification. The
// rest is in the row's menu (⋮, a right click, a long press, the Menu key or
// Shift+F10): Mark as read in the app, with its warning, how they reach you,
// their contact card (or where to add them, SenderCard.qml), block; a text's row, Add ▸ and Link to…, made from
// its newest text, as a message's row offers them.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: section

    required property var sioul
    required property var theme
    required property var window
    // The Porch (PorchPage.qml): its words on notices (`say`), the rows still new (`newOnes`).
    required property var porch

    // phonemsgs.rs's `view`: {lines: [{ids (their notices), notice, head, what, when, app,
    // said: [{time, from, text}], note, number, dial, known, texted, code, who, answer}],
    // links: {tel, sms}, texts, notices: [{conversation, notice, ids, targets, who, first,
    // when, count, sent, late}]}; `answer` (replies.rs's `Answer`): {phone, notice, app,
    // label, line, offered, read, texts, placeholder, note, read_item, read_warning,
    // on_phone, limit, mine: [{key, time, text, said, waiting, again, texts}]}.
    property var shown: ({ lines: [], links: { tel: false, sms: false }, texts: false, notices: [] })
    readonly property bool canCall: !!section.shown.links && section.shown.links.tel === true
    readonly property bool canText: !!section.shown.links && section.shown.links.sms === true
    // The line whose reply box is open (by its first notice), and what is
    // typed in each: kept as the lines are read again each minute.
    property string replyingTo: ""
    property var drafts: ({})
    // The rows shown: the Porch's section counts them.
    readonly property var textRows: section.porch.newOnes(section.shown.notices)
    readonly property var lineRows: section.porch.newOnes(section.shown.lines)
    readonly property int count: section.textRows.length + section.lineRows.length

    // The replies on their way to being written, by their line's key: their box waits.
    property var sending: ({})
    // Why the reply of each line, by its key, was not taken: said in its box.
    property var refused: ({})

    // What the acts write (a reply's request, a number blocked), off the window's thread:
    // `then` is given the answer, the rows then read again.
    readonly property ActsOff acts: ActsOff {
        sioul: section.sioul
    }
    function act(verb, args, then) {
        section.acts.act("phone-messages", { verb: verb, args: args || {} }, () => section.sioul.phoneMessages(verb, JSON.stringify(args || {})), then)
    }
    function textsAct(verb, args, then) {
        section.acts.act("texts", { verb: verb, args: args }, () => section.sioul.texts(verb, JSON.stringify(args)), then)
    }
    // The answer's words said in the status line, and the rows read again.
    function settled(answer) {
        section.answered(answer)
        section.reload()
    }
    function mark(name, key, value) {
        section[name] = Object.assign({}, section[name], { [key]: value })
    }

    // Made off the window's thread (`ask`): what was last made shows at
    // once, and the new view comes by `answered` (docs/store.md, "Threads").
    function reload() {
        section.take(section.sioul.ask("phone-messages-view", ""))
    }
    // What was taken last: the same again makes no row anew, under a reply being typed.
    property string taken: ""
    // A view come while a letter was being composed in the reply's box (an accent, a word of an
    // input method), taken once it is written.
    property string later: ""
    // The box of the reply open, and where the keyboard is in it, by its line; null when it is elsewhere.
    property Item box: null
    property var caret: null
    function take(text) {
        if (text === section.taken)
            return
        if (section.box !== null && section.box.inputMethodComposing === true) {
            section.later = text
            return
        }
        section.taken = text
        section.later = ""
        const view = JSON.parse(text || "null")
        // The Porch keeps its place as the rows change (ListPlace.qml).
        if (view)
            section.porch.keepPlace(() => section.shown = { lines: view.lines || [], links: view.links || { tel: false, sms: false }, texts: view.texts === true, notices: view.notices || [] })
    }

    function answered(answer) {
        if (answer && answer.said)
            section.sioul.status = answer.said
        return answer
    }

    // A reply from the box: through the notification's own Reply (a request
    // the phone decides once), or as one of Sioul's own texts; its state then
    // under their messages. The box waits for the answer, its words kept; what refused it is said
    // in the box, or in the status line once the box is closed.
    function send(line, words) {
        const answer = line.answer
        const typed = words.trim()
        const key = line.key
        if (!answer || typed === "" || section.sending[key] === true)
            return
        section.mark("refused", key, "")
        section.mark("sending", key, true)
        const then = sent => {
            section.mark("sending", key, false)
            if (sent.said) {
                section.mark("refused", key, sent.said)
                if (section.replyingTo !== key)
                    section.sioul.status = sent.said
                return
            }
            // The first reply in an app that marks the conversation read said so once.
            if (answer.note !== "")
                section.sioul.setViewFlag("replies-note-" + answer.app, true)
            // Given whole, so that its box, which stays with its row, is emptied too.
            section.mark("drafts", key, "")
            if (section.replyingTo === key)
                section.replyingTo = ""
            section.reload()
        }
        // A text from the phone it came to, never another's SIM.
        if (answer.texts)
            section.textsAct("send", { to: line.modelData.dial, body: typed, phone: answer.phone }, then)
        else
            section.act("reply", { phone: answer.phone, verb: "reply", notice: answer.notice, app: answer.app, line: answer.line, words: typed }, then)
    }

    // Taken back while it waits for the phone, said at once ("Taking it back…", no
    // Take back again; too late, said, when the phone had taken it already); sent
    // again (a new key) where that fits.
    function takeBack(key) {
        section.act("take-back", { key: key }, section.settled)
    }
    function sendAgain(answer, mine) {
        if (mine.texts)
            section.textsAct("again", { key: mine.key }, section.reload)
        else
            // The conversation's notification now, never the refused reply's own, which its app may have replaced:
            // the phone finds its first, on its way, through any notification of the conversation (L-2).
            section.act("reply", { phone: answer.phone, verb: "reply", notice: answer.notice, app: answer.app, line: answer.line, words: mine.text, again: mine.key }, section.settled)
    }

    // A line's main action: Reply where offered; else text back, call back, or its number copied.
    function mainOf(line, canReply) {
        if (canReply)
            return { id: "reply", text: section.sioul.text("replies-reply"), icon: "mail-reply-sender" }
        if (line.texted && (section.canText || section.shown.texts))
            return { id: "text", text: section.sioul.text("calls-text-back"), icon: "mail-message-new" }
        if (line.texted && section.canCall)
            return { id: "call", text: section.sioul.text("calls-call-back"), icon: "call-start" }
        if (line.dial !== "" && !section.canCall && !section.canText && !section.shown.texts)
            return { id: "copy", text: section.sioul.text("calls-copy"), icon: "edit-copy" }
        return { id: "", text: "", icon: "" }
    }

    // The rest, in its menu.
    function moreOf(line, main) {
        const more = []
        if (main !== "call" && line.texted && section.canCall)
            more.push({ id: "call", text: section.sioul.text("calls-call-back"), icon: "call-start" })
        // The app's own Mark as read, with its warning first (decision 13).
        if (!!line.answer && line.answer.read && !line.answer.texts)
            more.push({ id: "app-read", text: line.answer.read_item, icon: "" })
        // A text: its conversation on the Texts page.
        if (!!line.answer && line.answer.texts)
            more.push({ id: "texts", text: section.sioul.text("replies-open-texts"), icon: "sioul-texts" })
        if (line.dial !== "") {
            more.push({ id: "sheet", text: section.sioul.text("attention-sheet-sender"), icon: "" })
            more.push({ id: "contact", text: section.sioul.text("sender-contact"), icon: section.theme.kindIcons["contact"] })
            more.push({ id: "block", text: section.sioul.text("calls-block"), icon: "dialog-cancel" })
        }
        return more
    }

    function chosen(id, row) {
        const line = row.modelData
        if (id === "reply") {
            section.mark("refused", row.key, "")
            section.replyingTo = row.key
        } else if (id === "text") {
            if (section.shown.texts)
                section.window.openTexts(line.dial)
            else
                Qt.openUrlExternally("sms:" + line.dial)
        } else if (id === "call") {
            Qt.openUrlExternally("tel:" + line.dial)
        } else if (id === "copy") {
            section.window.copy(line.number)
            section.sioul.status = section.sioul.text("calls-copied")
        } else if (id === "app-read") {
            readAsk.answer = line.answer
            readAsk.ask(section.sioul.text("replies-read-title"), line.answer.read_warning, section.sioul.text("replies-read-confirm"))
        } else if (id === "texts") {
            section.window.openTexts(line.dial)
        } else if (id === "sheet") {
            section.window.openPersonSheet("", JSON.stringify(["tel:" + line.dial]))
        } else if (id === "contact") {
            section.window.openSender({ phone: line.dial, name: line.who || "" })
        } else if (id === "block") {
            blockAsk.number = line.dial
            blockAsk.ask(section.sioul.text("phonemsgs-block-title"), section.sioul.textWith("phonemsgs-block-ask", "number", line.number), section.sioul.text("calls-block"))
        }
    }

    spacing: 0
    visible: section.count > 0
    Component.onCompleted: section.reload()

    // At each minute's turn (a sender's time may have come), and when the Porch is sorted again.
    Connections {
        target: section.window

        function onNowChanged() {
            section.reload()
        }
    }
    Connections {
        target: section.sioul

        function onPorchChanged() {
            section.reload()
        }
        function onAnswered(key, answer) {
            if (key === "phone-messages-view ")
                section.take(answer)
        }
    }

    // A text the Texts page holds, not read yet: one row, its sender and first
    // words, opening it there (23 October 2026); the phone's notification of it
    // is folded into it in Rust (`texts::folding`).
    Repeater {
        model: section.textRows

        delegate: NoticeRow {
            id: notice

            required property var modelData
            readonly property string placeKey: notice.modelData.notice.id

            objectName: "textNotice"
            sioul: section.sioul
            theme: section.theme
            compact: section.porch.narrowRows
            notice: notice.modelData.notice
            iconName: "sioul-texts"
            // A text that came 5 minutes or more after it was sent says when it was sent too.
            note: notice.modelData.sent ? section.sioul.textArgs("texts-notice-late", JSON.stringify({ sent: notice.modelData.sent, late: notice.modelData.late || "" })) : ""
            mainText: section.sioul.text("ui-open")
            mainIcon: "sioul-texts"
            // Its newest text, as Add… and Link to… in its menu make things from it (docs/texts.md, "A text is an object").
            more: notice.modelData.address && String(notice.modelData.conversation).indexOf(",") < 0 ? [{ id: "contact", text: section.sioul.text("sender-contact"), icon: section.theme.kindIcons["contact"] }] : []
            onChosen: id => {
                if (id === "contact")
                    section.window.openSender({ text: notice.modelData.address, tie: notice.modelData.address })
            }
            source: notice.modelData.address ? { uri: notice.modelData.address, kind: "text", key: notice.modelData.address, title: notice.modelData.who || "" } : null
            window: section.window
            onOpened: section.window.openTexts(notice.modelData.conversation)
            onMainPressed: section.window.openTexts(notice.modelData.conversation)
            onReadPressed: section.porch.say("read", notice.modelData)
            onDismissPressed: section.porch.say("dismiss", notice.modelData)
        }
    }
    KeptRows {
        id: replyRows

        keyOf: line => line.notice.id
        list: section.lineRows

        delegate: NoticeRow {
            id: line

            required property int rowKey
            readonly property var modelData: replyRows.entry(line.rowKey)
            readonly property string placeKey: line.modelData.notice.id
            // What it offers a reply from here; null for an older phone's lines (Text back as before).
            readonly property var answer: line.modelData.answer || null
            readonly property string key: line.modelData.ids && line.modelData.ids.length > 0 ? line.modelData.ids[0] : ""
            readonly property bool replying: section.replyingTo !== "" && section.replyingTo === line.key
            readonly property bool canReply: line.answer !== null && (line.answer.offered || line.answer.texts)
            readonly property var main: section.mainOf(line.modelData, line.canReply && !line.replying)
            readonly property string replySaid: section.refused[line.key] || ""
            readonly property bool sending: section.sending[line.key] === true

            sioul: section.sioul
            theme: section.theme
            compact: section.porch.narrowRows
            notice: line.modelData.notice
            iconName: line.modelData.code ? "dialog-password" : "mail-message"
            chips: line.modelData.app ? [line.modelData.app] : []
            mainText: line.main.text
            mainIcon: line.main.icon
            more: section.moreOf(line.modelData, line.main.id)
            onMainPressed: section.chosen(line.main.id, line)
            onReadPressed: section.porch.say("read", line.modelData)
            onDismissPressed: section.porch.say("dismiss", line.modelData)
            onChosen: id => section.chosen(id, line)

            // Its earlier messages, under the newest: the time, the writer in a group, the words (plain text, never a link opened).
            Repeater {
                model: (line.modelData.said || []).slice(0, -1)

                delegate: RowLayout {
                    id: message

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 10

                    Label {
                        Layout.alignment: Qt.AlignTop
                        text: message.modelData.time
                        textFormat: Text.PlainText
                        font.pixelSize: 13
                        font.features: { "tnum": 1 }
                        color: section.theme.muted
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: text !== ""
                        text: (message.modelData.from !== "" ? message.modelData.from + " · " : "") + message.modelData.text
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 13
                        color: section.theme.text
                    }
                }
            }
            // Your replies from this computer, under their messages, each with its state in words.
            Repeater {
                model: line.answer ? line.answer.mine : []

                delegate: ColumnLayout {
                    id: mine

                    required property var modelData

                    Layout.fillWidth: true
                    spacing: 2

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Label {
                            Layout.alignment: Qt.AlignTop
                            text: mine.modelData.time
                            textFormat: Text.PlainText
                            font.pixelSize: 13
                            font.features: { "tnum": 1 }
                            color: section.theme.muted
                        }
                        Label {
                            Layout.fillWidth: true
                            text: section.sioul.text("replies-you") + " · " + mine.modelData.text
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.pixelSize: 13
                            color: section.theme.text
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        text: mine.modelData.said
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        font.pixelSize: 13
                        color: section.theme.muted
                    }
                    Flow {
                        visible: (mine.modelData.waiting && !mine.modelData.texts) || mine.modelData.again
                        Layout.fillWidth: true
                        spacing: 6

                        Button {
                            visible: mine.modelData.waiting && !mine.modelData.texts
                            flat: true
                            text: section.sioul.text("replies-take-back")
                            onClicked: section.takeBack(mine.modelData.key)
                        }
                        Button {
                            visible: mine.modelData.again
                            flat: true
                            text: section.sioul.text("replies-send-again")
                            onClicked: section.sendAgain(line.answer, mine.modelData)
                        }
                    }
                }
            }
            // The reply's box, under the line: Send (Ctrl+Enter), Escape closes; what is typed kept.
            ColumnLayout {
                visible: line.replying
                Layout.fillWidth: true
                spacing: 4

                Label {
                    visible: line.answer !== null && line.answer.note !== "" && !section.sioul.viewFlag("replies-note-" + line.answer.app)
                    Layout.fillWidth: true
                    text: line.answer ? line.answer.note : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.pixelSize: 13
                    color: section.theme.muted
                }
                TextArea {
                    id: words

                    objectName: "replyWords"
                    Layout.fillWidth: true
                    placeholderText: line.answer ? section.theme.plain(line.answer.placeholder) : ""
                    textFormat: TextEdit.PlainText
                    wrapMode: TextEdit.Wrap
                    readOnly: line.sending
                    text: section.drafts[line.key] || ""
                    onTextChanged: section.drafts[line.key] = words.text
                    Accessible.name: placeholderText
                    // This Escape is the field's, before the card's or the page's beside it.
                    Keys.onShortcutOverride: event => {
                        if (event.key === Qt.Key_Escape)
                            event.accepted = true
                    }
                    Keys.onPressed: event => {
                        if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && (event.modifiers & Qt.ControlModifier)) {
                            section.send(line, words.text)
                            event.accepted = true
                        } else if (event.key === Qt.Key_Escape) {
                            section.replyingTo = ""
                            event.accepted = true
                        }
                    }
                    onInputMethodComposingChanged: {
                        if (!words.inputMethodComposing && section.later !== "")
                            Qt.callLater(section.take, section.later)
                    }
                    onVisibleChanged: {
                        if (words.visible)
                            section.box = words
                    }
                    onCursorPositionChanged: words.kept()
                    onActiveFocusChanged: {
                        if (words.activeFocus)
                            words.kept()
                        else
                            Qt.callLater(words.gone)
                    }
                    function kept() {
                        if (words.activeFocus)
                            section.caret = { key: line.key, at: words.cursorPosition }
                    }
                    // Left for another field, never when its row is only made again.
                    function gone() {
                        if (!words.activeFocus && section.box === words)
                            section.caret = null
                    }
                    // Made again as the rows change: the keyboard where it was in it, or not in it at all.
                    Component.onCompleted: {
                        if (!line.replying)
                            return
                        const was = section.caret
                        section.box = words
                        words.cursorPosition = was !== null && was.key === line.key ? Math.min(was.at, words.length) : words.length
                        if (was !== null && was.key === line.key)
                            words.forceActiveFocus()
                    }
                }
                // The characters left, near the limit only.
                Label {
                    visible: line.answer !== null && words.length > line.answer.limit - 200
                    text: line.answer ? section.sioul.textWith("replies-left", "count", String(line.answer.limit - words.length)) : ""
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: section.theme.muted
                }
                Label {
                    visible: line.replySaid !== ""
                    Layout.fillWidth: true
                    text: line.replySaid
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: section.theme.muted
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Button {
                        enabled: !line.sending && words.text.trim() !== "" && line.answer !== null && words.length <= line.answer.limit
                        text: section.sioul.text("replies-send")
                        onClicked: section.send(line, words.text)
                    }
                    Button {
                        flat: true
                        text: section.sioul.text("ui-cancel")
                        onClicked: section.replyingTo = ""
                    }
                }
            }
            // Its notification gone, or its Reply closed to Sioul: on the phone (a text: Text back).
            Label {
                visible: line.answer !== null && !line.canReply && !line.modelData.texted
                Layout.fillWidth: true
                text: line.answer ? line.answer.on_phone : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.muted
            }
            Label {
                // Someone your address books do not name: their number, under who the app said they are.
                visible: line.modelData.number !== "" && line.modelData.number !== line.notice.who && !line.modelData.known
                Layout.fillWidth: true
                text: line.modelData.number
                textFormat: Text.PlainText
                font.pixelSize: 13
                font.features: { "tnum": 1 }
                color: section.theme.muted
            }
            Label {
                visible: line.modelData.note !== ""
                Layout.fillWidth: true
                text: line.modelData.note
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.muted
            }
        }
    }
    // Mark as read, asked once with its warning: the phone sends the app's own action, nothing else.
    ConfirmDialog {
        id: readAsk

        property var answer: null

        sioul: section.sioul
        theme: section.theme
        onConfirmed: {
            if (readAsk.answer)
                section.act("reply", { phone: readAsk.answer.phone, verb: "read", notice: readAsk.answer.notice, app: readAsk.answer.app, line: readAsk.answer.line, words: "" }, section.settled)
        }
    }
    // Blocking is asked once: their calls go to voicemail, their messages stay on the phone.
    ConfirmDialog {
        id: blockAsk

        property string number: ""

        sioul: section.sioul
        theme: section.theme
        onConfirmed: section.act("block", { number: blockAsk.number }, section.settled)
    }
}
