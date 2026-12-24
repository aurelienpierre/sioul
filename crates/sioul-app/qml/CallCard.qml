// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A call's card (docs/porch.md, "A call's card"): a call of one of your
// phones as an object of its own, read by its address (`callCard(address)`,
// calls.rs `card`). Its head says what it was ("Missed call from Noa
// Linden") and when; its first section the call itself, the most useful
// first: who, their number, when, how long, which way, answered or not, on
// which phone, and what the screening did when it screened it; its second
// what it is tied to, as every card lists its ties (RelatedList.qml): the
// card of whom it was with, the task it made, the call that closed it.
// Opened from the Porch's row of calls, a person's sheet, and any tie. Read
// only: a call is what the phone says it was, never written here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

CardFrame {
    // The type's word on the bar (the cards' one frame, 16 December 2026).
    typeKind: "call"
    id: card

    objectName: "callCard"

    required property var window
    // The call's address, `sioul:call/<phone>:<start>-<in|out>`.
    property string address: ""
    // What `callCard` read: {there, address, title, when, fields: [label, value, label, value, …], change, changeText}; {there: false, gone}.
    property var shown: null
    readonly property bool there: card.shown !== null && card.shown.there === true

    // Read from what was just given, never from the card's properties: on a phone the card may be
    // let go (another card opened) between the call and this read, which comes a moment later.
    function read() {
        const shown = card.address !== "" ? JSON.parse(card.sioul.callCard(card.address) || "{}") : null
        card.shown = shown
        tiesAgain.tries = 0
        if (shown && shown.there === true && card.host)
            card.host.named("", shown.title || "")
    }

    onAddressChanged: Qt.callLater(card.read)
    Component.onCompleted: card.read()

    // A call's ties are the tie index's alone, which the window makes on a thread of its own the
    // first time it is asked: none yet, they are read again a moment later, three times at most.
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

    iconName: "call-start"
    title: card.there ? card.shown.title : card.sioul.text("call-card-gone-title")
    when: card.there ? card.shown.when : ""
    editable: false
    why: card.there ? card.sioul.text("call-card-why") : ""
    // The light cards (15 December 2026): its title fixed, the links toolbar at the bottom;
    // a call of the phone's log is never deleted here (greyed, with why).
    light: true
    toolSource: card.there ? { uri: card.shown.address, kind: "call", key: card.shown.address, title: card.shown.title } : null
    deleteWhy: card.there ? card.sioul.text("call-card-why") : ""

    // Gone: its phone keeps its calls a month.
    CopyText {
        objectName: "callGone"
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

    // The call: each field's label, then its value standing out.
    Section {
        objectName: "callFields"
        visible: card.there
        Layout.fillWidth: true
        theme: card.theme
        title: card.sioul.text("call-card-section-call")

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

                    objectName: index % 2 === 1 ? "callValue" : ""
                    // Even places the labels, odd ones the values (two cells per field).
                    Layout.fillWidth: index % 2 === 1
                    Layout.topMargin: card.host.window.compact && index % 2 === 0 && index > 0 ? 6 : 0
                    sioul: card.sioul
                    theme: card.theme
                    // Its fields as read, none while the card is read again (a TypeError in the tests' log).
                    kind: index % 2 === 1 && ((card.shown && card.shown.fields) || [])[index - 1] === card.sioul.text("call-card-number") ? "phone" : "plain"
                    text: modelData
                    wrapMode: TextEdit.Wrap
                    font.pixelSize: index % 2 === 0 ? 13 : 15
                    font.weight: index % 2 === 0 ? Font.Normal : Font.DemiBold
                    color: index % 2 === 0 ? card.theme.muted : card.theme.text
                }
            }
        }
        // A number nobody knows that rang by its phone's calls line, or as a second call: what
        // decided it, opened at its very cell or switch (Settings ▸ Devices, that phone's card).
        Button {
            objectName: "callChange"
            visible: card.there && (card.shown.change || "") !== ""
            text: card.theme.plain(card.there ? card.shown.changeText || "" : "")
            Accessible.description: card.there ? (card.shown.fields || []).slice(-1)[0] || "" : ""
            onClicked: {
                const door = card.shown.change
                card.host.close()
                card.sioul.reminderOpened(door, "", "")
            }
        }
    }

    // What it is tied to: whom it was with, the task it made.
    Section {
        objectName: "callTies"
        visible: card.there
        Layout.fillWidth: true
        theme: card.theme
        title: card.sioul.text("call-card-section-ties")

        RelatedList {
            id: ties

            Layout.fillWidth: true
            sioul: card.sioul
            theme: card.theme
            uri: card.there ? card.shown.address : ""
            onOpenThing: item => card.window.openThing(item, true)
        }
        CopyText {
            sioul: card.sioul
            theme: card.theme
            activeFocusOnTab: false
            copyButton: false
            visible: ties.items.length === 0
            Layout.fillWidth: true
            text: card.sioul.text("call-card-no-ties")
            wrapMode: TextEdit.Wrap
            color: card.theme.muted
        }
    }
}
