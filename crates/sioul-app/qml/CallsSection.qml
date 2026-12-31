// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The calls your phones declined, and, from their call histories, the calls
// you missed and those of yours that did not reach them: rows of the Porch's
// "From your phone" on every device (docs/porch.md, "Calls declined" and
// "Calls"; docs/android.md, "Calls"):
// each shown at the times its caller may reach you, by phone or in writing;
// never counted, no badge. A row says who, the time of day it was, when;
// under it a later call that rang, the voicemail your operator mailed; that
// one may have been left otherwise is said once, in the section's "?". Its
// main action texts back, writing before calls, else calls back (the
// phone's own apps, or on a computer the system's app for such links, KDE
// Connect handing them to your phone; else the number is copied: nothing is
// sent by Sioul); Dismiss, its "forget", takes it away on every device, with
// ten seconds to undo. A click opens its last call's card (CallCard.qml: the
// call, then its ties). The rest is in the row's menu (⋮, a right click, a
// long press, the Menu key or Shift+F10): the call's card, call back,
// listen, add to your contacts (Android's form on a phone, Sioul's on a
// computer), block, how they reach you, why it went to voicemail.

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

    // calls.rs's `view`: {lines: [{ids (their notices), notice, kind ("declined", "missed",
    // "unreached"), text, number, dial, known, hidden, doubt, message: {text, path, sound},
    // why, again, address (its last call's, `sioul:call/…`)}], phone, links: {tel, sms}}.
    property var shown: ({ lines: [], phone: false, links: { tel: false, sms: false } })
    // The voicemail being played: its line's first notice, and its sound's address.
    property string playing: ""
    property string playingUrl: ""
    // What its « Call back when it is open » is answered by (`thingWritten`).
    readonly property string whenOpen: "calls-when-open"
    // Lines whose "Why?" is open, by their first notice.
    property var whyShown: ({})
    readonly property bool onPhone: section.shown.phone === true
    readonly property bool canCall: !!section.shown.links && section.shown.links.tel === true
    readonly property bool canText: !!section.shown.links && section.shown.links.sms === true
    // The rows shown: the Porch's section counts them.
    readonly property var rows: section.porch.newOnes(section.shown.lines)
    readonly property int count: section.rows.length

    // Made off the window's thread (`ask`): what was last made shows at
    // once, and the new view comes by `answered` (docs/store.md, "Threads").
    function reload() {
        section.take(section.sioul.ask("calls-view", ""))
    }
    function take(text) {
        const view = JSON.parse(text || "null")
        // The Porch keeps its place as the rows change (ListPlace.qml).
        if (view)
            section.porch.keepPlace(() => section.shown = { lines: view.lines || [], phone: view.phone === true, links: view.links || { tel: false, sms: false } })
    }

    // A row's act, made off the window's thread (`callsAct`: a voicemail's inboxes read, a number
    // blocked in the settings, Java asked), its answer ({said, url}) said and given to `then` when it
    // comes (`callsActed`); a stand-in without it, through the old door at once.
    property int acts: 0
    property var acting: ({})

    function act(verb, args, then) {
        const json = JSON.stringify(args || {})
        if (typeof section.sioul.callsAct !== "function") {
            section.acted(section.sioul.callsAction(verb, json), then)
            return
        }
        section.acts += 1
        const token = "calls-" + section.acts
        const acting = Object.assign({}, section.acting)
        acting[token] = then || null
        section.acting = acting
        section.sioul.callsAct(token, verb, json)
    }

    function acted(text, then) {
        const answer = JSON.parse(text || "null")
        if (answer && answer.said)
            section.sioul.status = answer.said
        if (then)
            then(answer)
    }

    Connections {
        target: section.sioul
        ignoreUnknownSignals: true

        function onCallsActed(token, answer) {
            if (!(token in section.acting))
                return
            const then = section.acting[token]
            const acting = Object.assign({}, section.acting)
            delete acting[token]
            section.acting = acting
            section.acted(answer, then)
        }
    }

    // A row's main action, written first: a text before a call (docs/research.md,
    // finding 29); else a call back; else, a computer with no app for them, its number copied.
    // A call of yours that did not reach them says "Text them" and "Call again".
    function textWord(line) {
        return section.sioul.text(line.kind === "unreached" ? "calls-text-them" : "calls-text-back")
    }

    function callWord(line) {
        return section.sioul.text(line.kind === "unreached" ? "calls-call-again" : "calls-call-back")
    }

    function mainOf(line) {
        if (line.dial === "")
            return { id: "", text: "", icon: "" }
        if (section.canText)
            return { id: "text", text: section.textWord(line), icon: "mail-message-new" }
        if (section.canCall)
            return { id: "call", text: section.callWord(line), icon: "call-start" }
        return { id: "copy", text: section.sioul.text("calls-copy"), icon: "edit-copy" }
    }

    // The row's other actions, in its menu: a call back after the text.
    // A row's call, its last, on its card (CallCard.qml).
    function openCard(line) {
        if ((line.address || "") !== "")
            section.window.openThing({ kind: "call", uri: line.address, title: line.who || "" })
    }

    function moreOf(line) {
        const more = []
        if ((line.address || "") !== "")
            more.push({ id: "card", text: section.sioul.text("calls-open-card"), icon: "call-start" })
        if (line.dial !== "" && section.canText && section.canCall)
            more.push({ id: "call", text: section.callWord(line), icon: "call-start" })
        // An office's number while it does not answer (`offices::closed_now`): its call waits for its hours.
        if ((line.closed || "") !== "")
            more.push({ id: "when-open", text: section.sioul.text("calls-back-when-open"), icon: "chronometer" })
        if (line.message && line.message.sound !== null && line.message.sound !== undefined)
            more.push({ id: "listen", text: section.sioul.text("calls-listen"), icon: "media-playback-start" })
        if (line.dial !== "" && !line.known)
            more.push({ id: "contact", text: section.sioul.text("calls-add-contact"), icon: "contact-new" })
        if (line.dial !== "") {
            more.push({ id: "block", text: section.sioul.text("calls-block"), icon: "dialog-cancel" })
            more.push({ id: "sheet", text: section.sioul.text("attention-sheet-sender"), icon: "" })
        }
        // Why it went to voicemail: a declined call's alone.
        if ((line.why || "") !== "")
            more.push({ id: "why", text: section.sioul.text("calls-why"), icon: "" })
        return more
    }

    function chosen(id, line, key) {
        if (id === "card")
            section.openCard(line)
        else if (id === "text")
            Qt.openUrlExternally("sms:" + line.dial)
        else if (id === "call")
            Qt.openUrlExternally("tel:" + line.dial)
        else if (id === "copy") {
            section.window.copy(line.number)
            section.sioul.status = section.sioul.text("calls-copied")
        } else if (id === "listen") {
            section.act("listen", { path: line.message.path, sound: line.message.sound }, answer => {
                if (answer && answer.url) {
                    section.playingUrl = answer.url
                    section.playing = key
                }
            })
        } else if (id === "when-open") {
            section.sioul.hoursAct(section.whenOpen, "call-when-open", JSON.stringify({ key: line.card }))
        } else if (id === "contact") {
            // Android's own form on a phone; Sioul's in Contacts on a computer.
            if (section.onPhone)
                section.act("add-contact", { number: line.dial })
            else
                section.window.newContactWith(line.number)
        } else if (id === "block") {
            blockAsk.number = line.dial
            blockAsk.ask(section.sioul.text("calls-block-title"), section.sioul.textWith(section.onPhone ? "calls-block-ask" : "calls-block-ask-elsewhere", "number", line.number), section.sioul.text("calls-block"))
        } else if (id === "sheet") {
            section.window.openPersonSheet("", JSON.stringify(["tel:" + line.dial]))
        } else if (id === "why") {
            const next = Object.assign({}, section.whyShown)
            next[key] = !next[key]
            section.whyShown = next
        }
    }

    spacing: 0
    visible: section.count > 0
    Component.onCompleted: section.reload()

    // At each minute's turn (a caller's time may have come), and when the Porch is sorted again.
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
        // « Call back when it is open »: what was made is said in the status line, and what was not.
        function onThingWritten(token, answer) {
            if (token === section.whenOpen && (JSON.parse(answer).error || "") !== "")
                section.sioul.status = JSON.parse(answer).error
        }
        function onAnswered(key, answer) {
            if (key === "calls-view ")
                section.take(answer)
        }
    }

    function rowAt(index) {
        return lines.itemAt(index)
    }
    // A voicemail sounding in one of the rows: the Porch is kept made meanwhile (PageKeeper.qml).
    function soundPlaying() {
        for (let i = 0; i < lines.count; i++) {
            const row = section.rowAt(i)
            if (row !== null && row.sounding === true)
                return true
        }
        return false
    }

    Repeater {
        id: lines

        model: section.rows

        delegate: NoticeRow {
            id: line

            required property var modelData
            readonly property string key: line.modelData.ids.length > 0 ? line.modelData.ids[0] : ""
            readonly property string placeKey: line.modelData.notice.id
            readonly property bool sounding: !!voicemail.made && voicemail.made.playing === true

            sioul: section.sioul
            theme: section.theme
            compact: section.porch.narrowRows
            notice: line.modelData.notice
            readonly property var main: section.mainOf(line.modelData)

            iconName: "call-start"
            mainText: line.main.text
            mainIcon: line.main.icon
            more: section.moreOf(line.modelData)
            onMainPressed: section.chosen(line.main.id, line.modelData, line.key)
            onOpened: section.openCard(line.modelData)
            onDismissPressed: {
                if (section.playing === line.key)
                    section.playing = ""
                section.porch.say("dismiss", line.modelData)
            }
            onChosen: id => section.chosen(id, line.modelData, line.key)

            // The same number's later call, which rang: you may have spoken already.
            Label {
                visible: (line.modelData.again || "") !== ""
                Layout.fillWidth: true
                text: line.modelData.again || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.muted
            }
            // An office that does not answer now, and when it does.
            Label {
                objectName: "callClosed"
                visible: (line.modelData.closed || "") !== ""
                Layout.fillWidth: true
                text: line.modelData.closed || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.muted
            }
            Label {
                visible: !!line.modelData.message
                Layout.fillWidth: true
                text: line.modelData.message ? line.modelData.message.text : ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.text
            }
            Label {
                visible: section.whyShown[line.key] === true
                Layout.fillWidth: true
                text: line.modelData.why
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: section.theme.muted
            }
            // The voicemail's sound, played here once asked (AudioPlayer.qml).
            Loader {
                id: voicemail

                // What it holds, once made.
                readonly property var made: voicemail.item

                active: section.playing === line.key && section.playingUrl !== ""
                visible: active
                Layout.fillWidth: true

                sourceComponent: Component {
                    AudioPlayer {
                        source: section.playingUrl
                        sioul: section.sioul
                        theme: section.theme
                    }
                }
            }
        }
    }
    // Android's own blocked numbers: calls and texts, for every app; the phone's page.
    Button {
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        visible: section.onPhone
        flat: true
        Layout.alignment: Qt.AlignLeft
        text: section.sioul.text("calls-open-blocked")
        onClicked: section.act("open-blocked", {})
    }
    // Blocking is asked once: their calls go to voicemail for good, listed nowhere.
    ConfirmDialog {
        id: blockAsk

        property string number: ""

        sioul: section.sioul
        theme: section.theme
        onConfirmed: {
            // The list read again once the number is blocked.
            section.act("block", { number: blockAsk.number }, () => section.reload())
        }
    }
}
