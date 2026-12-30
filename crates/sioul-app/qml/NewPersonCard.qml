// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A new person's side card over whatever asked for it (review 62 R62-6): an agenda's card in
// Agenda ⚙ (a modal dialog, over the settings' panel), the « New agenda » and « Subscribe »
// forms, wherever they show. The window's card host lies under every dialog and panel, so a
// card opened there from one of them was out of sight. This is the same side card
// (ThingCard.qml, a person being made), in a popup over the window: opened last, it shows
// above the dialog that asked. It closes once the person is made, or with ✕ or a phone's
// Back, or Escape where no field takes it: in the name, Escape clears what was typed and keeps
// the field, as in the window's card host (CardFrame.qml), so ✕ closes it there (review 64 R64-4).
// A name typed is made as it closes, as the card host makes it. Whoever asked
// knows the person made by its token's start (`fill.asker`, `thingMade`).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafePopup {
    id: popup

    required property var sioul
    required property var theme
    required property var window
    readonly property ThingCard card: thing
    // What the card was opened with: {relation, of, asker}.
    property var fill: ({})
    // Why the last « Créer » made nobody (a name taken), "" for none: shown on the popup, since
    // the window's status line may lie under the dialog that asked.
    property string problem: ""
    readonly property bool compact: popup.window !== null && popup.window !== undefined && popup.window.compact === true

    objectName: "newPersonCard"
    parent: Overlay.overlay
    modal: true
    padding: 0
    // On a phone the whole room inside the safe margins (SafePopup's `safeGap` on each side):
    // Qt moves a popup inside its margins but never shrinks a size it was given (review 64 R64-3).
    width: popup.compact ? popup.roomWidth - 2 * popup.safeGap : Math.min(600, popup.roomWidth - 2 * popup.theme.gap)
    height: popup.compact ? popup.roomHeight - 2 * popup.safeGap : Math.min(680, popup.roomHeight - 2 * popup.theme.gap)
    x: popup.parent ? Math.round((popup.parent.width - popup.width) / 2) : 0
    y: popup.parent ? Math.round((popup.parent.height - popup.height) / 2) : 0
    closePolicy: Popup.CloseOnEscape

    // A new person's card, with `fill` ({relation, of, asker}).
    function start(fill) {
        popup.fill = fill || ({})
        popup.problem = ""
        host.opened += 1
        host.ref = { card: "thing", kind: "person", making: true, fill: popup.fill }
        thing.openedAt = host.opened
        popup.open()
        thing.startNew("person", popup.fill, false)
    }

    // Closed: a name typed and not yet asked for is made, as the card host makes it when its
    // card is left; one already asked for is not asked again. Each opening counted, so that a
    // late answer never takes the card back.
    onAboutToHide: {
        if (thing.making && thing.makingToken === "")
            thing.leave()
        host.opened += 1
        host.ref = null
    }

    background: PopupGround {
        theme: popup.theme
    }

    // What the side card asks of its host (CardHost.qml): no card behind it, its ✕ and Back
    // closing the popup, each opening counted.
    QtObject {
        id: host

        readonly property bool inPage: false
        readonly property var window: popup.window
        readonly property var previous: null
        property int opened: 0
        property var ref: null

        function named(itemId, title) {
        }
        function close() {
            popup.close()
        }
        function back() {
            popup.close()
        }
        function personAsked(what, value) {
        }
    }

    // The person made: the popup closes, the one who asked takes them (its own `thingMade`);
    // not made, why is said here.
    Connections {
        target: popup.sioul
        ignoreUnknownSignals: true

        function onThingMade(token, answer) {
            const asker = typeof popup.fill.asker === "string" ? popup.fill.asker : ""
            if (!popup.visible || asker === "" || !token.startsWith(asker + "-"))
                return
            const read = JSON.parse(answer || "{}")
            if (read.kind !== "person")
                return
            if ((read.id || "") === "") {
                popup.problem = read.problem || ""
                return
            }
            Qt.callLater(popup.close)
        }
    }

    contentItem: ColumnLayout {
        spacing: 0

        Label {
            objectName: "newPersonProblem"
            visible: popup.problem !== ""
            text: popup.problem
            textFormat: Text.PlainText
            color: popup.theme.warm
            wrapMode: Text.Wrap
            Layout.fillWidth: true
            Layout.margins: popup.theme.gap
        }
        ThingCard {
            id: thing

            objectName: "newPersonThing"
            Layout.fillWidth: true
            Layout.fillHeight: true
            sioul: popup.sioul
            theme: popup.theme
            window: popup.window
            host: host
            // A phone's card has no ✕ (its Back closes it); over a dialog, it does.
            closeShown: true
        }
    }
}
