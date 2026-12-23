// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Lier à… » beside « Enregistrer » on the types kept in a form (creation
// design §2, step 8; TieHold.qml): what is chosen is held once, never the
// thing itself, counted on the button, and sent with the form's fields as its
// `ties` when it is saved; a form opened again, or cancelled, holds nothing.
// The project's form and the paper's stand for the eight (each takes the same
// button and sends the same field). Run by tools/qml-test.sh.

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

    Component {
        id: projectMade

        ProjectDialog {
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

        // A new project is the person's own until « Pour un client » is ticked: nothing guessed.
        function test_a_new_project_is_for_a_client_only_when_said() {
            const dialog = createTemporaryObject(projectMade, root)
            dialog.edit("", null, { title: "Cuisine" })
            const forClient = find(dialog.contentItem, "projectForClient")
            verify(!forClient.checked, "unticked as it opens")
            dialog.save()
            compare(mock.saved[0].edit.kind, "", "the person's own")
            compare(mock.saved[0].edit.client, "")
            tryVerify(() => dialog.saving === "", 2000, "told")
            dialog.edit("", null, null)
            forClient.checked = true
            dialog.save()
            compare(mock.saved[1].edit.kind, "project", "for a client once said")
            // An existing project keeps what it is.
            dialog.edit("p1", { title: "Cuisine", for_client: true, client: "Un client", rate: 0, budget: "", state: "open", area: "", outcome: "", waiting_for: "", look_again: "", record: "", ai: false }, null)
            verify(forClient.checked, "a client's project stays one")
        }

        // « Enregistrer » hands the save over and waits to be told: written, the form closes on
        // the project; refused, it stays open with why; a second press meanwhile asks nothing.
        function test_a_project_s_save_is_told_later() {
            const dialog = createTemporaryObject(projectMade, root)
            let made = ""
            dialog.saved.connect(id => made = id)
            dialog.edit("", null, { title: "Cuisine" })
            tryVerify(() => dialog.opened, 2000)
            dialog.save()
            dialog.save()
            compare(mock.saved.length, 1, "asked once while it waits")
            verify(dialog.opened, "open until told")
            compare(find(dialog.footer, "projectSave").enabled, false, "« Enregistrer » waits")
            tryVerify(() => made === "p2", 2000, "told: the project made")
            verify(!dialog.opened)
            // Refused: kept open, why said.
            dialog.edit("", null, { title: "Cuisine" })
            tryVerify(() => dialog.opened, 2000)
            dialog.save()
            mock.projectSaved("another form's", JSON.stringify({ error: "not this one" }))
            compare(dialog.problem, "", "another save's answer is not this form's")
            mock.projectSaved(dialog.saving, JSON.stringify({ error: "Un projet a besoin d'un titre." }))
            compare(dialog.problem, "Un projet a besoin d'un titre.")
            verify(dialog.opened, "kept open")
            verify(find(dialog.footer, "projectSave").enabled, "pressable again")
        }

        // Review 17 R17-8: cancelled while its save waits, the late answer opens nothing.
        function test_a_cancelled_project_form_ignores_its_late_answer() {
            const dialog = createTemporaryObject(projectMade, root)
            let made = ""
            dialog.saved.connect(id => made = id)
            dialog.edit("", null, { title: "Cuisine" })
            tryVerify(() => dialog.opened, 2000)
            dialog.save()
            const token = dialog.saving
            verify(token !== "")
            dialog.reject()
            tryVerify(() => !dialog.opened, 2000)
            compare(dialog.saving, "", "closed: no save waits for this form")
            mock.projectSaved(token, JSON.stringify({ id: "p9" }))
            wait(50)
            compare(made, "", "the late answer opens nothing")
        }

        // A form's « Lier à… » beside its buttons; what it holds goes with « Enregistrer ».
        function test_a_project_is_saved_with_what_it_holds() {
            const dialog = createTemporaryObject(projectMade, root)
            dialog.edit("", null, { title: "Cuisine", tie: "mid:a@example.org" })
            const hold = find(dialog.footer, "formLinkTo")
            verify(hold !== null && hold.visible, "beside « Enregistrer »")
            hold.take({ uri: "sioul:note/devis.md" })
            dialog.save()
            compare(mock.saved.length, 1)
            compare(mock.saved[0].edit.ties, ["sioul:note/devis.md"])
            compare(mock.saved[0].edit.tie, "mid:a@example.org", "Add…'s own tie kept apart")
            tryVerify(() => !dialog.opened, 2000, "closed once told it is written")
            // Opened again: nothing held.
            dialog.edit("p1", { title: "Cuisine", for_client: false, client: "", rate: 0, budget: "", state: "open", area: "", outcome: "", waiting_for: "", look_again: "", record: "", ai: false }, null)
            compare(hold.ties, [])
            compare(hold.own, "sioul:project/p1", "an existing project never offered to itself")
        }
    }
}
