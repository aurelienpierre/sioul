// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A page's ⚙ (SettingsPanel.qml) reads its rows again when a setting changes
// elsewhere (13 December 2026, live refresh): an agent changing the hours
// through `sioul mcp`, the command line, another device. The window says
// `configChanged(kind)`; the panel open reads its rows again, a closed one
// reads nothing until it opens. Made-up rows, on a stand-in for Sioul. Run
// by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        signal configChanged(string kind)
        signal leaveSpamFound(string found)

        // What the hours' row says now: another program changes it.
        property string hours: "Monday 09:00–12:00"
        property int asked: 0

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function viewFlag(name) {
            return false
        }
        function leaveSpamLook() {
        }
        function settings(view) {
            mock.asked += 1
            return JSON.stringify([
                { key: "tasks.hours_shown", kind: "bool", label: "Working hours: " + mock.hours, help: "", value: false, choices: [], group: "", section: "", min: 0, max: 0, step: 1, unit: "" }
            ])
        }
    }

    Component {
        id: panelComponent

        SettingsPanel {
            sioul: mock
            theme: testTheme
            view: "tasks"
        }
    }

    TestCase {
        name: "ConfigChanged"
        when: windowShown

        function test_an_open_panel_reads_its_rows_again_when_a_setting_changes_elsewhere() {
            const panel = createTemporaryObject(panelComponent, root)
            panel.open()
            tryCompare(panel, "opened", true)
            tryVerify(() => panel.rows.length === 1 && panel.rows[0].label === "Working hours: Monday 09:00–12:00")
            // An agent set Monday's hours: the window says the hours changed.
            mock.hours = "Monday 09:00–13:00"
            mock.configChanged("hours")
            tryVerify(() => panel.rows[0].label === "Working hours: Monday 09:00–13:00", 2000, "read again while open")
            // Closed: nothing read until it opens again.
            panel.close()
            tryCompare(panel, "visible", false)
            const before = mock.asked
            mock.hours = "Monday 10:00–13:00"
            mock.configChanged("hours")
            wait(50)
            compare(mock.asked, before, "a closed panel reads nothing")
            panel.open()
            tryVerify(() => panel.rows[0].label === "Working hours: Monday 10:00–13:00", 2000, "read as it opens")
        }
    }
}
