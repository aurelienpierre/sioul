// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A section's head on the Rules page (RulesSection.qml) whose type's optional
// feature is off (docs/features.md, decision 6 of 22 December 2026): its
// sentence says its rules do nothing, with « Activer », which asks for the
// feature turned on and never opens or closes the section; a head of a
// feature on shows neither; on a phone's width (412 points) nothing goes past.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 400

    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    QtObject {
        id: mock

        function text(key) { return key }
        function textCounted(key, n) { return key + " " + n }
        function textArgs(key, args) { return key }
    }

    Component {
        id: headComponent

        RulesSection {
            width: root.width
            sioul: mock
            theme: phoneTheme
            narrow: true
            count: 3
        }
    }

    TestCase {
        name: "RulesSection"
        when: windowShown

        function child(item, name) {
            if (item.objectName === name)
                return item
            for (const kid of item.children) {
                const found = child(kid, name)
                if (found)
                    return found
            }
            return null
        }

        function test_a_feature_off_says_so_with_turn_on() {
            const head = createTemporaryObject(headComponent, root, { section: { id: "movement", name: "Movements", order: 3, add: "", type: "movement", feature_off: "budgets", off_said: "Budgets is off: these rules do nothing." } })
            const said = child(head, "rulesSectionOff")
            const button = child(head, "rulesSectionTurnOn")
            verify(said.visible && said.text === "Budgets is off: these rules do nothing.")
            verify(button.visible)
            compare(button.text, "feature-turn-on")
            const asked = []
            let toggled = 0
            head.turnOn.connect(f => asked.push(f))
            head.toggled.connect(() => toggled++)
            mouseClick(button)
            compare(asked, ["budgets"])
            compare(toggled, 0, "the section neither opened nor closed")
            const at = button.mapToItem(root, 0, 0)
            verify(at.x + button.width <= root.width + 0.5, "within 412 points")
        }

        function test_a_feature_on_says_nothing() {
            const head = createTemporaryObject(headComponent, root, { section: { id: "message", name: "Mail", order: 2, add: "", type: "message", feature_off: "", off_said: "" } })
            verify(!child(head, "rulesSectionOff").visible)
            verify(!child(head, "rulesSectionTurnOn").visible)
        }
    }
}
