// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// How a link opens a conversation of texts, or one text, on the Texts page (main.qml's
// `openTexts`, `openTalk`, `openText`; docs/texts.md, "A text is an object"). Where a text is, is asked off the window's thread: the phones' logs
// are read whole the first time.

import QtQuick

QtObject {
    id: door

    // The main window (main.qml): `page`, `textsPage`, `cardHost`, `openCard`, `linkLeaves`.
    required property var window
    // Sioul's backend: `telephony`, `texts`, `askSaid`, and its `answered` signal (`heard`).
    required property var sioul
    // Where a link opened the conversation shown: {page, card}; null once Texts is Texts' own
    // again. What Back gives is the window's (LinkTrail.qml).
    property var from: null
    // The text asked and not yet answered: {asked, address, title, fromCard}.
    property var opening: null
    // A conversation for the system's own messages app (a test puts its own).
    property var outside: url => Qt.openUrlExternally(url)

    readonly property int place: 14

    // Whether this device reads the texts: a computer, or a phone with the part Texts on.
    function read() {
        return !door.sioul.telephony || JSON.parse(door.sioul.texts("readable", "{}") || "{}").readable === true
    }

    function openTexts(id, text, from) {
        door.opening = null
        if (!door.read()) {
            if (id !== "")
                door.outside("sms:" + id)
            return
        }
        door.window.page = door.place
        door.from = from || null
        if (id !== "" && door.window.textsPage)
            door.window.textsPage.select(id, text || "")
    }

    // A conversation opened by a link: Back and Escape return where it was, its card again.
    function openTalk(id, text) {
        const host = door.window.cardHost
        const from = { page: door.window.page, card: host.open ? host.ref : host.leftRef }
        if (door.read()) {
            door.window.linkLeaves("")
            host.leave()
        }
        door.openTexts(id, text, from)
    }

    // One text, by its address (a tie, a note's link): its conversation, at it; its card where
    // it is not here any more (the card says why), or where this device reads no conversation.
    function openText(address, title, fromCard) {
        if (!door.read()) {
            door.showCard(address, title, fromCard)
            return
        }
        const args = JSON.stringify({ address: address })
        door.opening = { asked: "text-talk " + args, address: address, title: title, fromCard: fromCard }
        door.sioul.askSaid("text-talk", args)
    }

    function heard(asked, answer) {
        const opening = door.opening
        if (opening === null || asked !== opening.asked)
            return
        door.opening = null
        const found = JSON.parse(answer || "{}")
        if (found.there === true && (found.conversation || "") !== "")
            door.openTalk(found.conversation, found.address)
        else
            door.showCard(opening.address, opening.title, opening.fromCard)
    }

    // Over the page a phone's card covers, as any card of an object.
    function showCard(address, title, fromCard) {
        door.window.openCard({ kind: "text", srcKey: address, title: title }, fromCard)
    }
}
