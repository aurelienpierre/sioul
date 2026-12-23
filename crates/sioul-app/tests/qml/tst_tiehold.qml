// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Lier à… » beside « Enregistrer » on the types kept in a form (creation
// design §2, step 8; TieHold.qml): what is chosen is held once, never the
// thing itself, counted on the button, and sent with the form's fields as its
// `ties` when it is saved; a form opened again, or cancelled, holds nothing.
// The paper's form stands for the types still kept in a form (each takes the same
// button and sends the same field); a project has its side card (ThingCard.qml). Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 520
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var saved: []
        property string status: ""

        function text(key) { return key === "ui-link-existing" ? "Lier à…" : key }
        function textWith(key, name, value) { return key + " " + value }
        function settings(view) { return "[]" }
        function uriOf(kind, id) { return "sioul:" + kind + "/" + id }
        function thingKinds() { return "[]" }
        function searchThings(query, kind, from) {
            return JSON.stringify([{ uri: "sioul:note/devis.md", kind: "note", title: "Devis" }, { uri: "sioul:project/p1", kind: "project", title: "Lui-même" }])
        }
        function linkThings(a, b) { return "" }
        // As the window's backend: written by another thread, told a moment later.
        signal projectSaved(string token, string answer)
        function saveProject(token, id, edit) {
            mock.saved.push({ what: "project", id: id, edit: JSON.parse(edit) })
            Qt.callLater(() => mock.projectSaved(token, JSON.stringify({ id: id || "p2" })))
        }
        function savePaper(id, edit) {
            mock.saved.push({ what: "paper", id: id, edit: JSON.parse(edit) })
            return ""
        }
        function papers() { return JSON.stringify({ kinds: [{ id: "id", name: "Pièce d'identité" }], persons: [] }) }
        function household() { return "{}" }
        function chosenName(url) { return url }
    }

    Component {
        id: holdMade

        TieHold {
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "TieHold"
        when: windowShown

        function init() {
            mock.saved = []
        }

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            for (const kid of item.children || []) {
                const found = find(kid, name)
                if (found)
                    return found
            }
            return item.contentItem && item.contentItem !== item ? find(item.contentItem, name) : null
        }

        // Held once each, never the thing itself; counted on the button; a press opens the chooser.
        function test_what_is_chosen_is_held_once() {
            const hold = createTemporaryObject(holdMade, root, { kind: "project", thingId: "p1" })
            compare(hold.own, "sioul:project/p1")
            compare(hold.text, "Lier à…")
            hold.take({ uri: "sioul:note/devis.md" })
            hold.take({ uri: "sioul:note/devis.md" })
            hold.take({ uri: "sioul:project/p1" })
            hold.take(null)
            compare(hold.ties, ["sioul:note/devis.md"])
            compare(hold.text, "Lier à…  1")
            compare(hold.Accessible.name, "Lier à… (1)")
            hold.clicked()
            verify(hold.picker !== null && hold.picker.chooseOnly, "a chooser that only chooses")
            hold.clear()
            compare(hold.ties, [])
        }

    }
}
