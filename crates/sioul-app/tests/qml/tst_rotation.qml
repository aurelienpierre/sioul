// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Roulement » on an agenda's card (RotationForm.qml; custody planner,
// phase 1) on a stand-in for Sioul, at a phone's width: the rotation read off
// the window's thread, its fields filled; « Poser les tours » gives what the
// form says, the preset chosen by its id; what does not fit is said under it.
// Invented holders.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal answered(string key, string answer)

        property var saved: []
        property string refusal: ""
        readonly property var view: ({ exists: false, presets: [{ id: "weekend-and-wednesday", words: "A Wednesday, then a weekend" }, { id: "every-other-weekend", words: "Every other weekend" }], rotation: { id: "", about: "", persons: [], calendar: "local/turns", holders: [{ name: "", address: "" }, { name: "", address: "" }], pattern: { weeks: 2, start: "2026-12-28", turns: [], rest: 0, through_place: true, drop: "08:30", pick: "16:30" }, months: 12 }, bag: { on: false, list: "local/tasks", items: ["Sports kits"] }, lists: [{ id: "local/other", words: "Other" }, { id: "local/tasks", words: "Tasks" }] })

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function ask(kind, json) { return kind === "rotation-view" ? JSON.stringify(mock.view) : "" }
        function saveRotation(json) {
            mock.saved = mock.saved.concat([JSON.parse(json)])
            return mock.refusal
        }
    }

    Component {
        id: formComponent

        RotationForm {
            width: root.width
            sioul: mock
            theme: testTheme
            calendar: "local/turns"
        }
    }

    function find(item, name) {
        if (item.objectName === name)
            return item
        for (let i = 0; i < item.children.length; i++) {
            const found = root.find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

    TestCase {
        name: "Rotation"
        when: windowShown

        function init() {
            mock.saved = []
            mock.refusal = ""
        }

        function test_the_form_lays_what_it_says() {
            const form = createTemporaryObject(formComponent, root)
            waitForRendering(form)
            compare(find(form, "rotationStart").text, "2026-12-28")
            verify(find(form, "rotationSchool").checked)
            find(form, "rotationAbout").text = "Children"
            find(form, "rotationName1").text = "Parent A"
            find(form, "rotationAddress1").text = "a@example.org"
            find(form, "rotationName2").text = "Parent B"
            find(form, "rotationAddress2").text = "b@example.org"
            find(form, "rotationPreset").currentIndex = 2
            mouseClick(find(form, "rotationLay"))
            compare(mock.saved.length, 1)
            const given = mock.saved[0]
            compare(given.preset, "every-other-weekend")
            compare([given.rotation.about, given.rotation.calendar, given.rotation.holders[1].address, given.rotation.pattern.start], ["Children", "local/turns", "b@example.org", "2026-12-28"])
            verify(!find(form, "rotationProblem").visible)
            const past = []
            const walk = item => { for (let i = 0; i < item.children.length; i++) { const c = item.children[i]; if (c.visible && c.width > 0 && c.mapToItem(root, 0, 0).x + c.width > root.width + 1) past.push(c.objectName || String(c)); walk(c) } }
            walk(form)
            compare(past, [], "nothing past a phone's edge")
        }

        function test_the_usual_bag_goes_with_it() {
            const form = createTemporaryObject(formComponent, root)
            waitForRendering(form)
            verify(!find(form, "rotationBagItems").visible)
            mouseClick(find(form, "rotationBag"))
            verify(find(form, "rotationBagItems").visible)
            compare(find(form, "rotationBagItems").text, "Sports kits")
            compare(find(form, "rotationBagList").currentIndex, 1)
            find(form, "rotationBagItems").text = "Sports kits\n\n Soft toys \n"
            mouseClick(find(form, "rotationLay"))
            compare(mock.saved[0].bag, { on: true, list: "local/tasks", items: ["Sports kits", "Soft toys"] })
        }

        function test_what_does_not_fit_is_said() {
            mock.refusal = "rotation-start"
            const form = createTemporaryObject(formComponent, root)
            waitForRendering(form)
            mouseClick(find(form, "rotationLay"))
            verify(find(form, "rotationProblem").visible)
            compare(find(form, "rotationProblem").text, "rotation-start")
        }
    }
}
