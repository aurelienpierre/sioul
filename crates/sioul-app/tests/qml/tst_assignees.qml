// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Whom a task is assigned to (AssigneesRow.qml): each person shown by name
// and copied as a message's people are; one taken off with ×; one added from
// the field, typed or chosen among the contacts' completions, never twice;
// nothing to change when the task cannot be changed. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 700
    height: 300

    Theme {
        id: light

        readonly property string chosen: ""
    }

    // Sioul's backend stands in: its words by their names, the clipboard as a list, the contacts' completions.
    QtObject {
        id: mock

        property var copied: []

        function text(id) {
            return id
        }
        function textWith(id, name, value) {
            return id + ":" + value
        }
        function copyText(words) {
            mock.copied = mock.copied.concat([words])
            return true
        }
        function completions(typed) {
            return typed.indexOf("al") >= 0 ? JSON.stringify(["Alex Martin <alex@example.org>"]) : "[]"
        }
    }

    Window {
        id: sioulWindow

        readonly property var theme: light

        width: 700
        height: 300
        visible: true

        Column {
            spacing: 8

            AssigneesRow {
                id: row

                property var said: []

                width: 680
                sioul: mock
                theme: light
                editable: true
                people: [{ name: "Sam Doe", address: "sam@example.org", contact: "sioul:contact/sam-1" }]
                onChanged: people => {
                    row.said = people
                    row.people = people
                }
            }
            AssigneesRow {
                id: shown

                width: 680
                sioul: mock
                theme: light
                editable: false
                people: [{ name: "", address: "desk@example.net", contact: "" }]
            }
            AssigneesRow {
                id: nobody

                width: 680
                sioul: mock
                theme: light
                editable: false
                people: []
            }
        }
    }

    TestCase {
        name: "AssigneesRow"
        when: windowShown

        function named(item, name) {
            const out = []
            const walk = node => {
                if (node.objectName === name)
                    out.push(node)
                for (let i = 0; i < node.children.length; ++i)
                    walk(node.children[i])
            }
            walk(item)
            return out
        }

        function init() {
            row.people = [{ name: "Sam Doe", address: "sam@example.org", contact: "sioul:contact/sam-1" }]
            row.said = []
            row.guests = []
        }

        // Shared supplies §4.7: before an event with guests, « Les invités de l'événement » completes
        // the field first and assigns every guest not there yet in one press; none left, no such line.
        function test_the_event_s_guests_in_one_press() {
            row.guests = ["sam@example.org", "noe@example.org", "lou@example.org"]
            const field = named(row, "assignedAdd")[0]
            compare(field.lead, "prepare-guests")
            field.text = "x"
            field.textEdited()
            compare(field.suggestions[0], "prepare-guests", "the first line")
            field.choose(0)
            compare(row.said.map(p => p.address), ["sam@example.org", "noe@example.org", "lou@example.org"], "Sam is there already: once")
            compare(field.text, "")
            compare(field.lead, "", "every guest assigned: no line")
        }

        function test_people_are_shown_by_name_and_copied() {
            const person = named(row, "assignedPerson")[0]
            compare(person.text, "Sam Doe")
            compare(person.both, "Sam Doe <sam@example.org>", "the same copies as a message's people")
            compare(named(shown, "assignedPerson")[0].text, "desk@example.net", "an address alone, without a name")
            compare(named(row, "assignedTitle")[0].text, "task-assigned-to")
        }

        function test_one_typed_is_added_once() {
            const field = named(row, "assignedAdd")[0]
            field.text = "Alex Martin <ALEX@example.org>, sam@example.org, no address"
            field.accepted()
            compare(row.said.length, 2, "Sam is there already; words without an address are left")
            compare(row.said[1].name, "Alex Martin")
            compare(row.said[1].address, "alex@example.org")
            compare(row.said[1].contact, "", "the card is found when the task is saved")
            compare(field.text, "", "the field emptied")
        }

        function test_one_chosen_among_the_contacts() {
            const field = named(row, "assignedAdd")[0]
            // The keys go to the window that has the focus: the row's own, not the test's.
            sioulWindow.requestActivate()
            tryVerify(() => sioulWindow.active, 2000, "the row's window active")
            field.forceActiveFocus()
            tryVerify(() => field.activeFocus)
            waitForRendering(field)
            keyClick("a")
            keyClick("l")
            compare(field.text, "al", "typed")
            tryVerify(() => field.suggestions.length === 1)
            keyClick(Qt.Key_Return)
            tryCompare(row, "said", [{ name: "Sam Doe", address: "sam@example.org", contact: "sioul:contact/sam-1" }, { name: "Alex Martin", address: "alex@example.org", contact: "" }])
        }

        function test_one_taken_off() {
            const remove = named(row, "assignedRemove")[0]
            verify(remove.visible)
            compare(remove.Accessible.name, "task-assigned-remove:Sam Doe")
            remove.clicked()
            compare(row.people.length, 0, "taken off")
        }

        function test_nothing_to_change_when_it_cannot_be_changed() {
            verify(!named(shown, "assignedAdd")[0].visible && !named(shown, "assignedRemove")[0].visible)
            verify(shown.visible, "its people still shown")
            verify(!nobody.visible, "no row for nobody when it cannot be changed")
        }
    }
}
