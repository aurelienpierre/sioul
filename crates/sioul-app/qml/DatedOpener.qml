// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A dated thing's card for a link or a reminder (main.qml's `openDated`): its
// kind and key from its address, read off the window's thread
// (`askSaid("dated-open")` → `dated::card`) and opened on its answer, the last
// asked alone. A kind of its own, so that an open DatedCard's re-read
// (`dated-card`, one job per kind in asked.rs) never drops it (review 89
// R89-1). Gone, or not read, it opens where it lives, as before (the window's
// `openThing` again, marked `datedGone`). `open` is false when it has none
// here (a past payment, a paid invoice) or Sioul cannot be asked.

pragma ComponentBehavior: Bound

import QtQuick

QtObject {
    id: opener

    // The main window (main.qml): `openCard`, `openThing`.
    required property var window
    // Sioul's backend: `askSaid`, and its `answered` signal (`heard`).
    required property var sioul
    // The opening asked and not yet answered: its question, the item, where it came from.
    property var opening: null

    function open(item, fromCard) {
        const uri = item.uri || ""
        const tail = prefix => {
            try {
                return decodeURIComponent(uri.slice(prefix.length))
            } catch (malformed) {
                return uri.slice(prefix.length)
            }
        }
        let kind = "", key = ""
        if (item.kind === "paper") {
            kind = "paper"
            key = item.key || tail("sioul:paper/")
        } else if (item.kind === "contract") {
            kind = "notice"
            key = item.key || tail("sioul:contract/")
        } else if (item.kind === "letter") {
            kind = "letter"
            key = item.key || tail("sioul:letter/")
        // An invoice an extension brought, or a PDF filed as one, has no dated card: Money ▸ Invoices.
        } else if (item.kind === "invoice" && !/^sioul:(external|filed)-invoice\//.test(uri)) {
            kind = "invoice"
            key = item.key || tail("sioul:invoice/")
        } else if (item.kind === "budget" && /^sioul:budget\/[^/]+\/\d+$/.test(uri)) {
            kind = "payment"
            key = uri
        }
        if (kind === "" || key === "" || item.datedGone === true || !opener.sioul || typeof opener.sioul.askSaid !== "function")
            return false
        const args = JSON.stringify({ kind: kind, key: key })
        opener.opening = { asked: "dated-open " + args, item: item, fromCard: fromCard, kind: kind, key: key }
        opener.sioul.askSaid("dated-open", args)
        return true
    }

    function heard(asked, answer) {
        const opening = opener.opening
        if (opening === null || asked !== opening.asked)
            return
        opener.opening = null
        let there = false
        try {
            there = JSON.parse(answer || "{}").there === true
        } catch (e) {
            there = false
        }
        if (there)
            opener.window.openCard({ kind: "dated", datedKind: opening.kind, srcKey: opening.key, title: opening.item.title || "" }, opening.fromCard)
        else
            opener.window.openThing(Object.assign({}, opening.item, { datedGone: true }), opening.fromCard)
    }
}
