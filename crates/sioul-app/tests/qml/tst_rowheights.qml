// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre
// qml-test: styled

// What stands on a row of a card or a form is drawn at one height, whatever it is (a field, a
// combo box, a number, an hour, a date, a button with or without an icon), at every text size:
// 32 points, or a line of its text and 4 points above and below (Theme.qml's `rowHeight`).
// First each control alone, then every control a details card shows, with the editors its pills
// open: a task's and an event's (CardHost.qml), and every type of the one side card
// (ThingCard.qml), on a phone of 412 points, in Sioul's own style. A bare button, which draws
// nothing at rest, has no height to hold; a pill and the links' bar have their own. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 891

    Theme {
        id: testTheme

        compact: true
        touch: true
    }
    CardsStandIn {
        id: mock
    }
    ThingsStandIn {
        id: thingMock
    }

    // The window's part a card's host reads.
    QtObject {
        id: shell

        readonly property bool compact: true
        readonly property var theme: testTheme
        property var thingShown: null
        readonly property var sioulLocale: Qt.locale("en_GB")
    }

    FontMetrics {
        id: line
    }

    // A window of its own: the styles read the theme of the window they stand in.
    ApplicationWindow {
        id: window

        readonly property var theme: testTheme

        width: 412
        height: 891
        visible: true

        Column {
            id: controls

            visible: false

            TextField { objectName: "a field"; text: "Agy" }
            TextField { objectName: "a field with a smaller text"; text: "Agy"; font.pixelSize: 12 }
            Button { objectName: "a button"; text: "Agy" }
            Button { objectName: "a button with an icon"; text: "Agy"; icon.name: "list-add" }
            Button { objectName: "an icon alone"; text: "Agy"; icon.name: "list-add"; display: AbstractButton.IconOnly }
            Button { objectName: "a choice"; text: "Agy"; checkable: true; checked: true; autoExclusive: true }
            Button { objectName: "a button with a caret"; text: "▾ Agy" }
            WrapButton { objectName: "a button that may wrap"; text: "Agy" }
            SpinBox { objectName: "a number" }
            PlainComboBox { objectName: "a combo box"; model: ["Agy"] }
            PlainComboBox { objectName: "a combo box typed in"; editable: true; model: ["Agy"] }
            TimeField { objectName: "an hour"; sioul: thingMock; theme: testTheme }
            DateField { objectName: "a date"; sioul: thingMock; theme: testTheme }
            ClockField { objectName: "a clock"; sioul: thingMock; theme: testTheme; text: "10:00" }
            PasswordField { objectName: "a password"; sioul: thingMock }
            AddressField { objectName: "an address"; sioul: thingMock; theme: testTheme }
        }
    }

    Component {
        id: hostMade

        CardHost {
            width: 412
            height: 891
            sioul: mock
            theme: testTheme
            window: shell
        }
    }
    Component {
        id: thingHostMade

        CardHost {
            width: 412
            height: 891
            sioul: thingMock
            theme: testTheme
            window: shell
        }
    }

    TestCase {
        name: "RowHeights"
        when: windowShown

        readonly property var sizes: [15, 22, 30]
        // What was drawn at another height, each said once; how many were measured.
        property var wrong: []
        property int measured: 0

        function rows(list) {
            return list.map(s => ({ tag: "text " + s, size: s }))
        }

        // The height a line of `font` asks.
        function wanted(font) {
            line.font = font
            return Math.max(32, Math.ceil(line.height) + 8)
        }

        function init() {
            wrong = []
            measured = 0
            testTheme.touch = true
        }

        function cleanup() {
            controls.visible = false
            testTheme.touch = true
        }

        function test_each_control_has_the_one_height_data() { return rows(sizes) }
        function test_each_control_has_the_one_height(data) {
            window.font.pixelSize = data.size
            controls.visible = true
            for (const touch of [true, false]) {
                testTheme.touch = touch
                wait(30)
                const room = touch ? 12 : 0
                for (const c of Array.from(controls.children)) {
                    // A field of several parts takes the font of the window it stands in.
                    const want = wanted(c.font !== undefined ? c.font : window.font) + room
                    compare(c.height, want, c.objectName + (touch ? " for a finger" : " on a computer"))
                    verify(!touch || c.height >= 44, c.objectName + ": 44 points to the finger")
                }
            }
        }

        function say(words) {
            if (wrong.indexOf(words) < 0)
                wrong = wrong.concat([words])
        }
        // Every control shown in the card and in what it opened, but its links' bar.
        function look(host, card, what) {
            const held = item => {
                for (let at = item; at; at = at.parent) {
                    if (at === card.toolbarItem)
                        return true
                }
                return false
            }
            for (const top of [host].concat(Array.from(window.Overlay.overlay.children))) {
                for (const c of FormWalk.shown(top, i => FormWalk.isLine(i) || FormWalk.isCombo(i) || FormWalk.isSpin(i) || FormWalk.isButton(i))) {
                    if (!c.background || !c.background.visible || FormWalk.isPill(c) || held(c))
                        continue
                    const drawn = c.height - c.topInset - c.bottomInset
                    measured += 1
                    if (Math.abs(drawn - wanted(c.font)) > 0.5)
                        say(what + ": " + FormWalk.named(c) + " is " + drawn + " high, not " + wanted(c.font))
                }
            }
        }
        // The card as it opens, then with each pill's menu or editor open.
        function lookAll(host, card, what) {
            wait(30)
            look(host, card, what)
            for (const pill of FormWalk.shown(host, FormWalk.isPill)) {
                if (pill.readOnly)
                    continue
                const name = pill.objectName
                pill.clicked()
                wait(30)
                look(host, card, what + ", " + name)
                for (const opened of Array.from(window.Overlay.overlay.children))
                    opened.visible = false
            }
        }

        function test_a_task_s_rows_have_the_one_height_data() { return rows(sizes) }
        function test_a_task_s_rows_have_the_one_height(data) {
            window.font.pixelSize = data.size
            const host = createTemporaryObject(hostMade, window.contentItem)
            // With steps, a call to an office, supplies planned, a place, a gathering, a meal, an
            // appointment, a turn that comes back; then a new one.
            for (const uid of ["t60", "t61", "t3", "t10", "t11", "t14", "t40", "t50", "t7"]) {
                verify(host.show({ kind: "step", owner: uid }), uid)
                lookAll(host, host.taskPanel, uid)
                host.close()
            }
            compare(host.startNewTask(null), "")
            lookAll(host, host.taskPanel, "a new one")
            compare(wrong, [])
            verify(measured > 100, "rows measured: " + measured)
        }

        function test_an_event_s_rows_have_the_one_height_data() { return rows(sizes) }
        function test_an_event_s_rows_have_the_one_height(data) {
            window.font.pixelSize = data.size
            const host = createTemporaryObject(hostMade, window.contentItem)
            verify(host.show({ kind: "event", srcKey: "/c/dentist.ics", srcStart: 4000000000 }))
            lookAll(host, host.eventCard, "an event")
            compare(wrong, [])
            verify(measured > 5, "rows measured: " + measured)
        }

        function test_every_side_card_s_rows_have_the_one_height_data() { return rows(sizes) }
        function test_every_side_card_s_rows_have_the_one_height(data) {
            window.font.pixelSize = data.size
            const host = createTemporaryObject(thingHostMade, window.contentItem)
            for (const kind of host.thingKinds) {
                verify(host.show({ kind: kind, itemId: "x" }), kind)
                tryVerify(() => host.thingCard !== null && host.thingCard.there && host.thingCard.kind === kind && host.thingCard.toolbarItem !== null, 5000, kind + ": its card")
                lookAll(host, host.thingCard, kind)
                host.close()
            }
            compare(wrong, [])
            verify(measured > 15, "rows measured: " + measured)
        }
    }
}
