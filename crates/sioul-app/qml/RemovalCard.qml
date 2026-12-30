// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Remove… for an agenda or a task list (9 December 2026; docs/client.md,
// "Agendas on their servers"), opened from Agenda ⚙ ▸ Your agendas (its
// card) and Tasks ⚙ ▸ Task lists (its line): a headed card (the owner's
// rule 3) that says what it holds, by kind; offers to move every item first
// into another agenda or list of yours that takes them (the default one
// first), or to remove them with it; says where it goes (its server, and
// what that server keeps of it; your devices, for one of this device's
// own; this device alone, for an account no longer set up), why it cannot
// go now (meetings with others on a server), which extension's sets go
// into it and that they go nowhere once it is gone, and where the copy set aside
// first can be found. Someone else's is left, a calendar read by its
// address unsubscribed, one whose owner is not known hidden here: each with
// its own sentence and button. What it would do is read off the window's
// thread (`ask`'s "agenda-removal": it reads every item); the removal
// itself runs in Sioul's own thread and says what it did on the status line.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: card

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The agenda or list, by its place, and its name for the title.
    property string place: ""
    property string name: ""
    // What removing it would do (`agendaRemoval`): {act, sentence, note, held, into, blocked, copy, devices}.
    property var removal: ({})
    // What went wrong, said in the card.
    property string problem: ""
    // Its items moved first (true), or removed with it.
    property bool moving: true
    readonly property var into: card.removal.into || []
    readonly property var held: card.removal.held || ({ events: 0, tasks: 0, meetings: 0 })
    readonly property bool holds: (card.held.events || 0) + (card.held.tasks || 0) > 0
    readonly property bool yours: card.removal.act === "remove" || card.removal.act === "forget"
    readonly property bool blocked: (card.removal.blocked || "") !== ""
    // The place its items go, chosen.
    readonly property string target: card.moving && card.into.length > 0 && intoChoice.currentIndex >= 0 ? card.into[intoChoice.currentIndex].id : ""

    // Done: the page reads its lists again.
    signal removed

    // Opened afresh for one agenda or list.
    function show(place, name) {
        card.place = place
        card.name = name
        card.problem = ""
        card.removal = ({})
        card.moving = true
        asked.again()
        card.open()
    }

    function take(text) {
        try {
            card.removal = JSON.parse(text || "{}")
        } catch (e) {
            card.removal = ({})
        }
        // An account no longer set up (its items most likely a test's or an old
        // import's): "Remove them with it" first, never its items poured unasked
        // into the default list (review S8).
        card.moving = card.into.length > 0 && card.removal.act !== "forget"
        intoChoice.currentIndex = card.into.length > 0 ? 0 : -1
    }

    // What the main button does, in its words.
    function confirmText() {
        switch (card.removal.act) {
        case "remove":
            return card.sioul.text(card.holds && card.moving && card.target !== "" ? "agenda-remove-move-confirm" : "agenda-remove-confirm")
        case "forget":
            return card.sioul.text(card.holds && card.moving && card.target !== "" ? "agenda-remove-move-confirm" : "agenda-forget-confirm")
        case "leave":
        case "hide":
            return card.sioul.text("agenda-leave-confirm")
        case "unsubscribe":
            return card.sioul.text("agenda-unsubscribe-confirm")
        case "mirror":
            return card.sioul.text("agenda-remove-mirror-confirm")
        default:
            return ""
        }
    }

    function confirm() {
        const how = card.yours && card.holds && card.moving && card.target !== "" ? "move:" + card.target : ""
        card.problem = card.sioul.removeAgendaAs(card.place, how)
        if (card.problem === "") {
            card.close()
            card.removed()
        }
    }

    readonly property Asked asked: Asked {
        sioul: card.sioul
        kind: "agenda-removal"
        args: card.place
        direct: () => card.sioul.agendaRemoval(card.place)
        onArrived: text => card.take(text)
    }

    objectName: "removalCard"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(560, (parent ? card.roomWidth : 560) - 2 * card.theme.gap)
    title: card.theme.plain(card.sioul.textWith("agenda-remove-title", "name", card.name))

    header: DialogHead {
        sioul: card.sioul
        theme: card.theme
        title: card.title
        closes: false
    }

    contentItem: ScrollView {
        id: scroll

        implicitHeight: Math.min(column.implicitHeight, (card.parent ? card.roomHeight : 700) - 160)
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            id: column

            width: scroll.availableWidth
            spacing: card.theme.rowGap

            CopyText {
                objectName: "removalProblem"
                sioul: card.sioul
                theme: card.theme
                activeFocusOnTab: false
                copyButton: false
                visible: card.problem !== ""
                Layout.fillWidth: true
                text: card.problem
                wrapMode: TextEdit.Wrap
                color: card.theme.warm
            }

            // What it holds, and where its items go first.
            Section {
                Layout.fillWidth: true
                theme: card.theme
                title: card.sioul.text("agenda-remove-card-holds")

                CopyText {
                    objectName: "removalSentence"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.removal.sentence || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                CopyText {
                    objectName: "removalBlocked"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: card.blocked
                    Layout.fillWidth: true
                    text: card.removal.blocked || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.warm
                }
                RadioButton {
                    objectName: "removalMove"
                    visible: card.yours && card.holds && !card.blocked && card.into.length > 0
                    Layout.fillWidth: true
                    text: card.sioul.text("agenda-remove-move")
                    checked: card.moving
                    onToggled: if (checked) card.moving = true
                }
                PlainComboBox {
                    id: intoChoice

                    objectName: "removalInto"
                    visible: card.yours && card.holds && !card.blocked && card.into.length > 0
                    enabled: card.moving
                    Layout.fillWidth: true
                    Layout.leftMargin: card.theme.indent
                    model: card.into.map(i => card.theme.plain(i.label))
                    Accessible.name: card.sioul.text("agenda-remove-move")
                }
                RadioButton {
                    objectName: "removalWithIt"
                    visible: card.yours && card.holds && !card.blocked && card.into.length > 0
                    Layout.fillWidth: true
                    text: card.sioul.text("agenda-remove-with-it")
                    checked: !card.moving
                    onToggled: if (checked) card.moving = false
                }
                CopyText {
                    objectName: "removalNoTarget"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: card.yours && card.holds && !card.blocked && card.into.length === 0
                    Layout.fillWidth: true
                    text: card.sioul.text("agenda-remove-no-target")
                    wrapMode: TextEdit.Wrap
                    color: card.theme.muted
                }
            }

            // Where it goes: its server and what it keeps, your devices, this device alone.
            Section {
                visible: (card.removal.note || "") !== "" || (card.removal.devices || "") !== "" || (card.removal.fed || "") !== ""
                Layout.fillWidth: true
                theme: card.theme
                title: card.sioul.text("agenda-remove-card-where")

                CopyText {
                    objectName: "removalNote"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: card.removal.note || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                // An extension's sets go into it: which, and that they go nowhere once it is removed.
                CopyText {
                    objectName: "removalFed"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: card.removal.fed || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
                CopyText {
                    objectName: "removalDevices"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: card.removal.devices || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
            }

            // The way back: the copy set aside first.
            Section {
                visible: (card.removal.copy || "") !== "" && !card.blocked
                Layout.fillWidth: true
                theme: card.theme
                title: card.sioul.text("agenda-remove-card-copy")

                CopyText {
                    objectName: "removalCopy"
                    sioul: card.sioul
                    theme: card.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: card.removal.copy || ""
                    wrapMode: TextEdit.Wrap
                    color: card.theme.text
                }
            }
        }
    }

    footer: DialogFoot {
        objectName: "removalFoot"
        sioul: card.sioul
        theme: card.theme
        // What it does cannot be undone: pressed, never by Ctrl+Enter.
        finishes: false
        mainText: card.blocked ? "" : card.confirmText()
        cancelText: card.sioul.text("agenda-keep")
        onAccepted: card.confirm()
        onRejected: card.close()
    }
}
