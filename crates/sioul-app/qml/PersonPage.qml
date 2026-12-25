// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A person's page, in the place of a contact's card (docs/persons.md): their side card
// (ThingCard.qml on the one frame, card-unity step 13d), with no margin around it, the page's
// ground and line being the card's. Its fields are theirs, each changed where it shows, with «
// Annuler »; under them, what their page gathers (PersonBlock.qml): papers, agendas, letters,
// money, cards, what reaches you, the foot's quiet buttons. Its links' bar at the bottom; Delete
// takes their own record alone, once « Annuler »'s seconds are past. Yours (`me`) has no
// relation and is never removed. On a phone it takes the page, as a card does.

pragma ComponentBehavior: Bound

import QtQuick

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window
    property string personId: ""
    readonly property ThingCard card: thing

    signal closeAsked
    signal openContact(string key)
    signal changed
    // "What Sioul keeps about…" and "Ends…": the page holding this one asks where (ContactsPage.qml).
    signal keepsAsked(var person)
    signal endAsked(var person)

    // What the side card asks of its host (CardHost.qml), for a card in a page's place: no card
    // behind it, its ✕ closing the page's place, each opening counted; what the person's own
    // block asks goes to the page (`personAsked`).
    QtObject {
        id: host

        readonly property bool inPage: true
        readonly property var window: page.window
        readonly property var previous: null
        property int opened: 0
        property var ref: null

        function named(itemId, title) {
        }
        function close() {
            page.closeAsked()
        }
        function back() {
            page.closeAsked()
        }
        function personAsked(what, value) {
            if (what === "keeps")
                page.keepsAsked(value)
            else if (what === "ends")
                page.endAsked(value)
            else if (what === "contact")
                page.openContact(value)
            else if (what === "changed")
                page.changed()
        }
    }

    ThingCard {
        id: thing

        objectName: "personCard"
        anchors.fill: parent
        sioul: page.sioul
        theme: page.theme
        window: page.window
        host: host
    }

    // The person shown, read again (a change made here or heard from elsewhere).
    function reload() {
        if (page.personId === "")
            return
        if (thing.kind !== "person" || thing.thingId !== page.personId) {
            host.opened += 1
            host.ref = { card: "thing", kind: "person", itemId: page.personId, making: false }
            thing.openedAt = host.opened
            thing.show("person", page.personId, false)
        } else {
            thing.cardAsk.againSaid()
            thing.ownReload()
        }
    }

    onPersonIdChanged: page.reload()
    Component.onCompleted: page.reload()

    // The person changed here or on another device: their card read again; the household too.
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onPersonsChanged() {
            page.reload()
        }
        function onThingWritten(token, answer) {
            if (JSON.parse(answer || "{}").kind === "person")
                page.changed()
        }
    }
}
