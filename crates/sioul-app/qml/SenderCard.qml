// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The contact card of whoever sent a message (docs/client.md, "A sender's contact card"): a
// text, another app's message on your phone, an e-mail, a paper letter; an app's own messages
// later need only say who sent them. Known, their card opens at once, and this sheet never
// shows. Else it says what the message gives (a number, a mail address, a postal address) and
// offers a new card filled with it, or a card you have, searched by name, to add that line to.
// A letter's sender known by their name alone: their card, or its missing address added. A number
// or an address on several people's cards: the one to open is chosen, none guessed.
// Nothing is written before a press: a new card is made by its own side card, a line is added
// after those the card holds, with « Undo » (`addToContact`, things.rs).
// Asked and read off the window's thread (`actOff` "sender-card", sendercard.rs).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: sheet

    required property var sioul
    required property var theme
    required property var window
    // Who was asked about ({text}, {letter}, {phone} or {email}, {name}); `tie`: what a new card
    // is tied to; `unproven`: nothing proves the address is theirs; `follow`: asked from a card.
    property var who: null
    // `sendercard::call`'s "find": {field, value, name, key, card, whole, near, holders, same, fill}.
    property var shown: null
    // The cards listed, [{key, name, detail}], and the one chosen; null for none.
    property var cards: []
    property var chosen: null
    property string problem: ""
    // The write asked and not answered yet, by its token.
    property string asked: ""
    property int asks: 0
    readonly property bool known: sheet.shown !== null && sheet.shown.key !== ""
    // Several people's cards hold it: one is opened, nothing is added.
    readonly property bool several: sheet.shown !== null && (sheet.shown.holders || []).length > 0
    readonly property bool adds: sheet.value !== "" && !sheet.several
    readonly property string value: sheet.shown !== null ? sheet.shown.value : ""

    readonly property ActsOff acts: ActsOff {
        sioul: sheet.sioul
    }

    // Their card, or this sheet: only for the last one asked about.
    function ask(who) {
        sheet.asks += 1
        const turn = sheet.asks
        sheet.close()
        sheet.acts.act("sender-card", Object.assign({ verb: "find" }, who), () => "{}", answer => {
            if (turn !== sheet.asks)
                return
            if (answer.problem !== undefined || answer.fill === undefined) {
                sheet.sioul.status = answer.problem || sheet.sioul.text("sender-failed")
                return
            }
            sheet.who = who
            if (answer.key !== "" && answer.whole) {
                sheet.openCard(answer.key)
                return
            }
            sheet.shown = answer
            sheet.cards = sheet.several ? answer.holders : answer.near
            sheet.chosen = answer.key !== "" && answer.near.length > 0 ? answer.near[0] : null
            sheet.problem = ""
            sheet.asked = ""
            query.text = ""
            sheet.open()
        })
    }

    function openCard(key) {
        sheet.window.openCard({ kind: "contact", srcKey: key }, sheet.who !== null && sheet.who.follow === true)
    }

    // A new contact's side card where you are, filled; made there, never here.
    function makeNew() {
        const fill = Object.assign({}, sheet.shown.fill)
        if (sheet.who.tie)
            fill.tie = sheet.who.tie
        sheet.close()
        sheet.window.cardHost.startNew("contact", fill)
    }

    // The cards whose name, organisation, number or address holds the words typed; none typed,
    // those of the sender's own name.
    function search() {
        const words = query.text.trim()
        if (sheet.shown === null)
            return
        if (words === "") {
            sheet.take(sheet.shown.near)
            return
        }
        const turn = sheet.asks
        sheet.acts.act("sender-card", { verb: "search", query: words, field: sheet.shown.field, value: sheet.value }, () => "{}", answer => {
            if (turn === sheet.asks && words === query.text.trim())
                sheet.take(answer.cards || [])
        })
    }
    // Another list: the card chosen stays so only while it is listed.
    function take(cards) {
        sheet.cards = cards
        if (sheet.chosen !== null && !cards.some(c => c.key === sheet.chosen.key))
            sheet.chosen = null
    }

    // The card chosen among those that hold the number already, opened.
    function openChosen() {
        if (sheet.chosen === null)
            return
        const key = sheet.chosen.key
        sheet.close()
        sheet.openCard(key)
    }

    function add() {
        if (sheet.chosen === null || sheet.asked !== "" || sheet.value === "")
            return
        sheet.problem = ""
        sheet.asked = "sender-add " + sheet.asks + " " + Date.now()
        sheet.sioul.addToContact(sheet.asked, sheet.chosen.key, sheet.shown.field, sheet.value)
    }

    readonly property Connections written: Connections {
        target: sheet.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, text) {
            if (sheet.asked === "" || token !== sheet.asked)
                return
            sheet.asked = ""
            const answer = JSON.parse(text || "{}")
            if (answer.problem) {
                sheet.problem = answer.problem
                return
            }
            // Left meanwhile: written all the same, said in the status line with its Undo.
            if (!sheet.opened)
                return
            sheet.close()
            sheet.openCard(answer.now)
        }
    }

    objectName: "senderCard"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? sheet.roomWidth : 520) - 2 * sheet.theme.gap)
    height: Math.min(implicitHeight, (parent ? sheet.roomHeight : 640) - 2 * sheet.theme.gap)
    title: sheet.shown === null ? "" : sheet.theme.plain(sheet.several && sheet.value !== "" ? sheet.sioul.textWith("sender-several", "name", sheet.value) : sheet.shown.same === true ? sheet.sioul.textWith("sender-same", "name", sheet.shown.name) : sheet.known ? sheet.sioul.textWith("sender-known", "name", sheet.shown.card) : (sheet.shown.name || sheet.value) !== "" ? sheet.sioul.textWith("sender-unknown", "name", sheet.shown.name || sheet.value.split("\n")[0]) : sheet.sioul.text("sender-nobody"))

    header: DialogHead {
        sioul: sheet.sioul
        theme: sheet.theme
        title: sheet.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: sheet.theme.rowGap

            // What the message gives, whole, before anything is done with it.
            CopyText {
                objectName: "senderValue"
                sioul: sheet.sioul
                theme: sheet.theme
                activeFocusOnTab: false
                copyButton: false
                visible: sheet.value !== ""
                Layout.fillWidth: true
                text: sheet.value
                wrapMode: TextEdit.Wrap
                color: sheet.theme.text
            }
            Label {
                objectName: "senderNothing"
                visible: sheet.shown !== null && sheet.value === ""
                Layout.fillWidth: true
                text: sheet.shown !== null && sheet.shown.field === "addresses" ? sheet.sioul.text("sender-no-address") : sheet.sioul.text("sender-no-number")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: sheet.theme.muted
            }
            Label {
                objectName: "senderUnproven"
                visible: sheet.who !== null && sheet.who.unproven === true
                Layout.fillWidth: true
                text: sheet.sioul.text("sender-unproven")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: sheet.theme.warm
            }
            Button {
                objectName: "senderNew"
                visible: !sheet.known && (!sheet.several || sheet.value === "")
                Layout.maximumWidth: parent.width
                Layout.preferredHeight: sheet.theme.touch ? 48 : implicitHeight
                highlighted: sheet.chosen === null
                text: sheet.sioul.text("sender-new")
                icon.name: "list-add"
                onClicked: sheet.makeNew()
            }
            Button {
                objectName: "senderOpen"
                visible: sheet.known
                Layout.maximumWidth: parent.width
                Layout.preferredHeight: sheet.theme.touch ? 48 : implicitHeight
                text: sheet.sioul.text("sender-open")
                icon.name: sheet.theme.kindIcons["contact"]
                icon.color: sheet.theme.text
                onClicked: {
                    const key = sheet.shown.key
                    sheet.close()
                    sheet.openCard(key)
                }
            }
            Label {
                visible: sheet.value !== "" || sheet.several
                Layout.fillWidth: true
                Layout.topMargin: sheet.theme.rowGap
                text: sheet.several ? sheet.sioul.text("sender-which") : sheet.sioul.text("sender-existing")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: sheet.theme.muted
            }
            TextField {
                id: query

                objectName: "senderSearch"
                visible: sheet.adds
                Layout.fillWidth: true
                placeholderText: sheet.sioul.text("sender-search")
                Accessible.name: sheet.sioul.text("sender-search")
                onTextEdited: searching.restart()
                onAccepted: sheet.search()
            }
            Timer {
                id: searching

                interval: 250
                onTriggered: sheet.search()
            }
            Repeater {
                model: sheet.value !== "" || sheet.several ? sheet.cards : []

                delegate: RadioDelegate {
                    id: cardRow

                    required property var modelData

                    objectName: "senderChoice"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.minimumHeight: sheet.theme.touch ? 48 : 0
                    checked: sheet.chosen !== null && sheet.chosen.key === cardRow.modelData.key
                    text: sheet.theme.plain(cardRow.modelData.name)
                    Accessible.name: [cardRow.modelData.name, cardRow.modelData.detail].filter(t => t !== "").join(", ")
                    onClicked: {
                        sheet.chosen = cardRow.modelData
                        cardRow.checked = Qt.binding(() => sheet.chosen !== null && sheet.chosen.key === cardRow.modelData.key)
                    }

                    contentItem: ColumnLayout {
                        spacing: 0

                        Label {
                            Layout.fillWidth: true
                            Layout.rightMargin: cardRow.indicator ? cardRow.indicator.width + cardRow.spacing : 0
                            text: cardRow.modelData.name
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: sheet.theme.text
                        }
                        Label {
                            visible: text !== ""
                            Layout.fillWidth: true
                            Layout.rightMargin: cardRow.indicator ? cardRow.indicator.width + cardRow.spacing : 0
                            text: cardRow.modelData.detail
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.pixelSize: 12
                            color: sheet.theme.muted
                        }
                    }
                }
            }
            Label {
                objectName: "senderNone"
                visible: sheet.value !== "" && sheet.cards.length === 0 && query.text.trim() !== "" && !searching.running
                Layout.fillWidth: true
                text: sheet.sioul.text("link-nothing")
                wrapMode: Text.Wrap
                color: sheet.theme.muted
            }
        }
    }

    footer: DialogFoot {
        sioul: sheet.sioul
        theme: sheet.theme
        mainName: "senderAdd"
        mainText: sheet.several ? (sheet.chosen !== null ? sheet.sioul.text("sender-open") : "") : sheet.chosen !== null && sheet.value !== "" ? sheet.sioul.textWith("sender-add", "name", sheet.chosen.name) : ""
        mainEnabled: sheet.asked === ""
        problem: sheet.problem
        onAccepted: sheet.several ? sheet.openChosen() : sheet.add()
        onRejected: sheet.close()
    }
}
