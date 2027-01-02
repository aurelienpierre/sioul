// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a device recognises the person's own places by, on their page (PlaceSigns.qml): each
// place's networks, the one this device is on added in one press, each taken off by its own; a
// phone's position; Android's question while it is not allowed. And a rule's place chosen among
// them (RuleValue.qml). Made-up places. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 500
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) { return key }
        function textWith(key, name, value) { return key + " " + value }
    }

    property var asked: []
    property var edited: []

    function all(item, test, out) {
        const found = out || []
        if (!item)
            return found
        if (test(item))
            found.push(item)
        for (const child of item.children || [])
            root.all(child, test, found)
        return found
    }
    function one(item, name) {
        return root.all(item, c => c.objectName === name)[0] || null
    }

    readonly property var computer: ({ phone: false, allowed: true, places: [{ id: "h", name: "Home", networks: ["Demo & One", "Demo-Two"], point: false }, { id: "w", name: "Workshop", networks: [], point: true }] })

    Component {
        id: signsComponent

        PlaceSigns {
            width: root.width
            sioul: mock
            theme: testTheme
            shown: root.computer
            onAsked: (act, place, network) => root.asked = [act, place, network]
        }
    }
    Component {
        id: valueComponent

        RuleValue {
            width: root.width
            sioul: mock
            theme: testTheme
            kind: "place"
            single: true
            things: [{ id: "me/h", name: "Home", available: true, also: ["me/h", "home"], only: "" }, { id: "away", name: "None of your places", available: true, also: ["away"], only: "place" }]
            onEdited: (value, until) => root.edited = value
        }
    }

    TestCase {
        name: "PlaceSigns"
        when: windowShown

        function test_a_place_s_networks_are_added_and_taken_off() {
            const signs = createTemporaryObject(signsComponent, root)
            waitForRendering(signs)
            verify(!root.one(signs, "placeAllow").visible && !root.one(signs, "placeAllowWhy").visible, "nothing to allow on a computer")
            const networks = root.all(signs, c => c.objectName === "placeNetwork")
            compare(networks.length, 2)
            compare(networks[0].Accessible.name, "place-network-remove Demo & One")
            mouseClick(networks[1])
            compare(root.asked, ["place-network-off", "h", "Demo-Two"])
            mouseClick(root.one(signs, "placeNetworkAdd:w"))
            compare(root.asked, ["place-network", "w", ""], "the network's name is read by Sioul, never here")
            verify(!root.one(signs, "placePointAdd:h").visible, "a computer has no position to give")
            mouseClick(root.one(signs, "placePointOff:w"))
            compare(root.asked, ["place-point-off", "w", ""])
            verify(!root.one(signs, "placePointOff:h").visible)
        }

        function test_a_phone_asks_android_by_a_press_alone() {
            root.asked = []
            const signs = createTemporaryObject(signsComponent, root, { shown: Object.assign({}, root.computer, { phone: true, allowed: false }) })
            waitForRendering(signs)
            compare(root.asked, [], "nothing asked by itself")
            verify(root.one(signs, "placeAllowWhy").visible)
            mouseClick(root.one(signs, "placeAllow"))
            compare(root.asked, ["place-allow", "", ""])
            mouseClick(root.one(signs, "placePointAdd:h"))
            compare(root.asked, ["place-point", "h", ""])
            signs.shown = Object.assign({}, root.computer, { phone: true, allowed: true })
            tryVerify(() => !root.one(signs, "placeAllow").visible, 2000, "allowed: no more said of it")
        }

        function test_a_rule_s_place_is_chosen_by_its_name() {
            const value = createTemporaryObject(valueComponent, root, { value: ["home"] })
            waitForRendering(value)
            const choice = root.one(value, "ruleValueChoice")
            verify(choice.visible)
            compare(choice.displayText, "Home", "a label written by hand shows its place")
            choice.activated(1)
            compare(root.edited, ["away"])
        }
    }
}
