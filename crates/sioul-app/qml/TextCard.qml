// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A text's card (docs/texts.md, "A text is an object"): a text of one of
// your phones as an object of its own, read by its address (`textCard`,
// texts.rs `card`), as a call's card reads a call. Its head says what it is
// ("A text from Noa Linden") and when it was written; its first section the
// text itself, the most useful first: whom it is with, their number, when
// it was written and when it arrived when that was late, on which phone, its
// words (selected and copied) and its media said, deleted on your phone
// when it was; then what it is tied to, as every card lists its ties
// (RelatedList.qml): the task made from it, the note quoting it, the
// payment it told of. Add ▾ makes something new from it, Link to… ties it to
// what exists (ThingActions.qml). Opened from the Texts page's bubble
// (Details…), a tie anywhere ("Made from"), the Porch. Read only: a text is
// what its phone says it was, never written here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

CardFrame {
    id: card

    objectName: "textCard"
    typeKind: "text"

    required property var window
    // The text's address, `sioul:text/<fingerprint>`.
    property string address: ""
    // What `textCard` read: {there, address, conversation, title, when, fields: [label, value, …],
    // words, parts, deleted, number}; {there: false, gone}.
    property var shown: null
    readonly property bool there: card.shown !== null && card.shown.there === true
    // The thing Add ▾ and Link to… start from: the text.
    readonly property var source: card.there ? { uri: card.shown.address, kind: "text", key: card.shown.address, title: card.shown.title } : null

    // Read from what was just given, never from the card's properties: on a phone the card may be
    // let go (another card opened) between the call and this read, which comes a moment later.
    function read() {
        const shown = card.address !== "" && typeof card.sioul.textCard === "function" ? JSON.parse(card.sioul.textCard(card.address) || "{}") : null
        card.shown = shown
        tiesAgain.tries = 0
        if (shown && shown.there === true && card.host)
            card.host.named("", shown.title || "")
    }

    onAddressChanged: Qt.callLater(card.read)
    Component.onCompleted: card.read()

    // Its ties come from the tie index, which the window makes on a thread of its own the first
    // time it is asked: none yet, they are read again a moment later, three times at most.
    Timer {
        id: tiesAgain

        property int tries: 0

        interval: 1500
        repeat: true
        running: card.there && ties.items.length === 0 && tiesAgain.tries < 3
        onTriggered: {
            tiesAgain.tries++
            ties.reload()
        }
    }
    iconName: "sioul-texts"
    // Something new made from it, a tie to what exists, its chain of ties: the frame's links'
    // bar, fixed at the card's bottom, never scrolled with its body (card-unity, step 5).
    toolSource: card.source
    toolbarName: "textActions"
    title: card.there ? card.shown.title : card.sioul.text("text-card-gone-title")
    when: card.there ? card.shown.when : ""
    editable: false
    why: card.there ? card.sioul.text("text-card-why") : ""

    // Gone: deleted in Sioul, or the part off here.
    CopyText {
        objectName: "textGone"
        sioul: card.sioul
        theme: card.theme
        activeFocusOnTab: false
        copyButton: false
        visible: card.shown !== null && !card.there
        Layout.fillWidth: true
        text: card.shown && card.shown.gone ? card.shown.gone : ""
        wrapMode: TextEdit.Wrap
        color: card.theme.muted
    }

    // The text: each field's label, then its value standing out; then its words and media.
    Section {
        objectName: "textFields"
        visible: card.there
        Layout.fillWidth: true
        theme: card.theme
        title: card.sioul.text("text-card-section-text")

        GridLayout {
            Layout.fillWidth: true
            columns: card.host.window.compact ? 1 : 2
            columnSpacing: card.theme.gap
            rowSpacing: card.host.window.compact ? 2 : 6

            Repeater {
                model: card.there ? card.shown.fields : []

                // Each selected and copied (CopyText.qml); the number as written or in the
                // international format.
                delegate: CopyText {
                    required property var modelData
                    required property int index

                    objectName: index % 2 === 1 ? "textValue" : ""
                    // Even places the labels, odd ones the values (two cells per field).
                    Layout.fillWidth: index % 2 === 1
                    Layout.topMargin: card.host.window.compact && index % 2 === 0 && index > 0 ? 6 : 0
                    sioul: card.sioul
                    theme: card.theme
                    kind: index % 2 === 1 && (card.shown.fields || [])[index - 1] === card.sioul.text("text-card-number") ? "phone" : "plain"
                    text: modelData
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: index % 2 === 0 ? 13 : 15
                    font.weight: index % 2 === 0 ? Font.Normal : Font.DemiBold
                    color: index % 2 === 0 ? card.theme.muted : card.theme.text
                }
            }
        }
        // Its words, as its people wrote them: selected and copied, never read as markup; their
        // web links open in the browser.
        CopyText {
            objectName: "textWords"
            visible: card.there && (card.shown.words || "") !== ""
            Layout.fillWidth: true
            Layout.topMargin: 6
            sioul: card.sioul
            theme: card.theme
            value: card.there ? card.shown.words || "" : ""
            // rich on purpose: escaped in Rust, web links alone made, shown whole (`reading::linkify_whole`), nothing loads.
            textFormat: TextEdit.RichText
            text: card.there ? (card.shown.html || card.theme.escaped(card.shown.words || "").replace(/\n/g, "<br>")).replace(/<a href=/g, '<a style="color:' + card.theme.accent + '" href=') : ""
            onLinkActivated: link => card.window.openOutside(link)
            wrapMode: TextEdit.Wrap
            font.pixelSize: card.theme.readingSize
            color: card.theme.text
        }
        Repeater {
            model: card.there ? (card.shown.parts || []) : []

            delegate: Label {
                required property string modelData

                Layout.fillWidth: true
                text: modelData
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: card.theme.muted
            }
        }
        Label {
            objectName: "textDeleted"
            visible: card.there && card.shown.deleted === true
            Layout.fillWidth: true
            text: card.sioul.text("texts-deleted-on-phone")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: card.theme.muted
        }
        // Whom it is with, in your contacts, or where to add their number (SenderCard.qml).
        SenderButton {
            sioul: card.sioul
            theme: card.theme
            window: card.window
            who: card.there && (card.shown.number || "") !== "" ? { text: card.shown.address, tie: card.shown.address, follow: true } : null
        }
        // Its whole conversation, where texts are read on this device.
        Button {
            objectName: "textOpenConversation"
            visible: card.there && (card.shown.conversation || "") !== ""
            flat: true
            text: card.sioul.text("text-card-open")
            onClicked: {
                const shown = card.shown
                const host = card.host
                // This card is where Back returns (main.qml, `openTalk`).
                card.window.openTalk(shown.conversation, shown.address)
                host.close()
            }
        }
    }

    // What it is tied to: what was made from it, what it was tied to by hand.
    Section {
        objectName: "textTies"
        visible: card.there
        Layout.fillWidth: true
        theme: card.theme
        title: card.sioul.text("text-card-section-ties")

        RelatedList {
            id: ties

            Layout.fillWidth: true
            sioul: card.sioul
            theme: card.theme
            uri: card.there ? card.shown.address : ""
            onOpenThing: item => card.window.openThing(item, true)
        }
        CopyText {
            objectName: "textNoTies"
            sioul: card.sioul
            theme: card.theme
            activeFocusOnTab: false
            copyButton: false
            visible: ties.items.length === 0
            Layout.fillWidth: true
            text: card.sioul.text("text-card-no-ties")
            wrapMode: TextEdit.Wrap
            color: card.theme.muted
        }
    }
}
