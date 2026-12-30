// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Do-not-disturb's settings (DndSetup.qml; the card « Maintenant »'s lines
// are tst_nowcard.qml's), each part where the window shows it: "device"
// (What reaches you ▸ Do not disturb), "list" (What reaches you ▸ Exceptions,
// the Always through list) and "phone" (This phone). On a stand-in for Sioul:
// no Sioul started, no profile read. Run by tools/qml-test.sh. The numbers
// are in ARCEP's ranges for fiction.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 900

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var changes: []
        property bool android: false
        // Starred people both ways (`stars::switch_view`), and each person's places, when on.
        property var starring: undefined
        property var people: [
            { id: "a", name: "Alice", phones: ["+33 1 99 00 12 34"], emails: ["alice@example.org"], notes: [] },
            { id: "b", name: "", phones: [], emails: ["bob@example.org"], notes: ["dnd-setup-no-number"] },
        ]
        // What the list does, in sentences: shown an item each (the pictures' review, point 6).
        function text(key) { return key === "dnd-setup-list-help" ? "The same list on every device. What reaches you is its row, above; the blocked never. On a phone, their messages ring." : key }
        function textWith(key, name, value) { return key + "(" + value + ")" }
        function textArgs(key, args) { return key + JSON.stringify(JSON.parse(args)) }
        function setup() {
            const s = { here: { on: true, line: "Sioul can silence this desktop's notifications, with Plasma's do-not-disturb.", lines: ["dnd-setup-plasma-mail"], consent: "", offers: [{ key: "plasma", label: "Plasma's notification settings" }] }, gnome: false, people: mock.people, problem: "", said: "", android: mock.android }
            if (mock.starring !== undefined)
                s.starring = mock.starring
            if (mock.android) {
                s.stars = { permission: true, summary: "Two people on your list are not starred on this phone.", missing: 2, people: [{ id: "a", name: "Alice", state: "not-starred", contact: "content://com.android.contacts/contacts/lookup/x/1" }, { id: "b", name: "bob@example.org", state: "no-number", contact: "" }] }
                s.steps = { on: true, running: true, sharing: true, battery: false, line: "dnd-steps-on", battery_line: "dnd-steps-battery" }
            }
            return JSON.stringify(s)
        }
        function dndSetup() { return mock.setup() }
        function dndChange(verb, json) {
            mock.changes = mock.changes.concat([[verb, JSON.parse(json)]])
            if (verb === "search")
                return JSON.stringify({ found: [{ uid: "u1", name: "Carol", detail: "+33 2 61 91 00 03" }], none: "" })
            return mock.setup()
        }
    }

    Component {
        id: setupComponent

        DndSetup {
            width: 412
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "DndSetup"

        // An item by its objectName under `item`.
        function named(item, name) {
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = named(kids[i], name)
                if (found)
                    return found
            }
            return null
        }
        when: windowShown

        function texts(item, out) {
            if (item.text !== undefined && typeof item.text === "string" && item.visible && item.text !== "")
                out.push(item.text)
            for (let i = 0; i < item.children.length; ++i)
                texts(item.children[i], out)
            return out
        }

        function overflow(item, right, out) {
            if (!item.visible)
                return out
            const at = item.mapToItem(root, 0, 0)
            if (item.width > 0 && at.x + item.width > right + 1)
                out.push((item.text || item.objectName || item.toString()) + " " + Math.round(at.x + item.width))
            for (let i = 0; i < item.children.length; ++i)
                overflow(item.children[i], right, out)
            return out
        }

        function cleanup() {
            mock.android = false
        }

        // What reaches you ▸ Do not disturb: this desktop's system alone.
        function test_a_computer_says_what_plasma_hides() {
            const setup = createTemporaryObject(setupComponent, root, { part: "device" })
            tryVerify(() => setup.shown.people.length === 2)
            const seen = texts(setup, [])
            verify(seen.indexOf("dnd-setup-here") >= 0, seen)
            verify(seen.indexOf("dnd-setup-plasma-mail") >= 0, seen)
            verify(seen.indexOf("Plasma's notification settings") >= 0, seen)
            verify(seen.indexOf("Alice") < 0, "the list is under Exceptions")
            verify(seen.indexOf("dnd-stars-title") < 0, "no stars on a computer")
            verify(seen.indexOf("dnd-steps-title") < 0, "no service on a computer")
        }

        // What reaches you ▸ Exceptions: the list alone, the same on every device.
        function test_the_list_names_each_person() {
            const setup = createTemporaryObject(setupComponent, root, { part: "list" })
            tryVerify(() => setup.shown.people.length === 2)
            const seen = texts(setup, [])
            verify(seen.indexOf("Alice") >= 0, seen)
            verify(seen.indexOf("+33 1 99 00 12 34 · alice@example.org") >= 0, seen)
            verify(seen.indexOf("bob@example.org") >= 0, "a person without a name shows by their address")
            verify(seen.indexOf("dnd-setup-no-number") >= 0, seen)
            verify(seen.indexOf("dnd-setup-plasma-mail") < 0, "this desktop's system is under Do not disturb")
            verify(seen.indexOf("dnd-stars-title") < 0, seen)
        }

        // Starred people both ways: the switch, what it does in a sentence, the books whose favourites
        // cannot be kept in step yet, and under each person where they are starred; within 412 px.
        function test_the_list_says_where_each_person_is_starred() {
            mock.changes = []
            mock.starring = { on: true, label: "stars-switch", said: "stars-switch-said", why: "", servers: ["Contacts (alex@cloud.example.org): its favourites cannot be kept in step yet."] }
            mock.people = [
                { id: "a", name: "Alice", phones: ["+33 1 99 00 12 34"], emails: [], notes: [], places: ["Starred on Moss.", "Not starred on a phone of yours yet."] },
                { id: "c", name: "Carol", phones: ["+33 2 61 91 00 03"], emails: [], notes: [], places: ["In no contact of Moss: Sioul cannot star them there."] }
            ]
            const setup = createTemporaryObject(setupComponent, root, { part: "list" })
            tryVerify(() => setup.shown.people.length === 2)
            const seen = texts(setup, [])
            for (const words of ["stars-switch", "stars-switch-said", "Starred on Moss.", "Not starred on a phone of yours yet.", "In no contact of Moss: Sioul cannot star them there.", "Contacts (alex@cloud.example.org): its favourites cannot be kept in step yet."])
                verify(seen.indexOf(words) >= 0, words + " in " + seen)
            const toggle = named(setup, "starsSwitch")
            verify(toggle.checked, "on")
            toggle.toggle()
            toggle.toggled()
            compare(mock.changes[mock.changes.length - 1][0], "stars")
            compare(mock.changes[mock.changes.length - 1][1].on, false)
            wait(50)
            compare(overflow(setup, 412, []).length, 0)
            // Off: no place said, the switch alone with what it would do.
            mock.starring = { on: false, label: "stars-switch", said: "stars-switch-said", why: "phone-stars-why", servers: [] }
            mock.people = [{ id: "a", name: "Alice", phones: ["+33 1 99 00 12 34"], emails: ["alice@example.org"], notes: [] }]
            setup.reload()
            const off = texts(setup, [])
            verify(off.indexOf("phone-stars-why stars-switch-said") >= 0, "the sentence before Android's question, on a phone: " + off)
            mock.starring = undefined
            mock.people = [
                { id: "a", name: "Alice", phones: ["+33 1 99 00 12 34"], emails: ["alice@example.org"], notes: [] },
                { id: "b", name: "", phones: [], emails: ["bob@example.org"], notes: ["dnd-setup-no-number"] },
            ]
        }

        function test_the_form_is_filled_anew_each_time() {
            mock.changes = []
            const setup = createTemporaryObject(setupComponent, root, { part: "list" })
            setup.edit({ id: "a", name: "Alice", phones: "+33 1 99 00 12 34", emails: "alice@example.org" })
            const seen = texts(setup, [])
            verify(seen.indexOf("+33 1 99 00 12 34") >= 0, seen)
            setup.edit({ id: "", name: "", phones: "", emails: "" })
            verify(texts(setup, []).indexOf("+33 1 99 00 12 34") < 0, "a new person's form is empty")
            setup.act("add", { id: "", name: "Dan", phones: "+33 3 53 01 00 04", emails: "" })
            compare(mock.changes[mock.changes.length - 1][0], "add")
            compare(mock.changes[mock.changes.length - 1][1].name, "Dan")
        }

        // This phone: its system, who on it is starred, Sioul kept in step; within 412 px.
        function test_a_phone_says_who_is_not_starred_and_fits_its_width() {
            mock.android = true
            const setup = createTemporaryObject(setupComponent, root, { part: "phone" })
            tryVerify(() => setup.shown.stars !== undefined)
            const seen = texts(setup, [])
            verify(seen.indexOf("dnd-setup-here") >= 0, seen)
            verify(seen.indexOf("Two people on your list are not starred on this phone.") >= 0, seen)
            verify(seen.indexOf("dnd-stars-open") >= 0, "Alice's contact to open")
            verify(seen.indexOf("dnd-steps-allow") >= 0, "the battery's question offered")
            verify(seen.indexOf("Alice") < 0, "the list itself is under Exceptions")
            wait(50)
            const wide = overflow(setup, 412, [])
            compare(wide.length, 0, "nothing past 412 px: " + wide.join(", "))
        }

        // Exceptions on a phone: the same list, no stars (they are under This phone).
        function test_the_list_on_a_phone_shows_no_stars() {
            mock.android = true
            const setup = createTemporaryObject(setupComponent, root, { part: "list" })
            tryVerify(() => setup.shown.stars !== undefined)
            const seen = texts(setup, [])
            verify(seen.indexOf("Alice") >= 0, seen)
            verify(seen.indexOf("dnd-stars-title") < 0, seen)
            verify(seen.indexOf("dnd-steps-title") < 0, seen)
            wait(50)
            compare(overflow(setup, 412, []).length, 0)
        }
    }
}
