// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A setting changed from a page's ⚙ (SettingsPanel.qml) is written by the
// settings' writer, off the window's thread (io-threads #5, the 0.6.0 queue's
// step 9): the call returns at once, the rows are not read before it is
// written (they would show the value as it was), then read again once it is,
// or its problem said. On a stand-in for Sioul that answers later, as the
// backend does. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1200
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property int reads: 0
        property var asked: []
        signal settingWritten(string key, string problem)

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + " " + value
        }
        function viewFlag(name) {
            return false
        }
        function settings(view) {
            mock.reads += 1
            return JSON.stringify([{ key: "row.one", kind: "bool", label: "Row one", help: "", value: false, choices: [], group: "Group", section: "", min: 0, max: 0, step: 1, unit: "" }])
        }
        function setSetting(key, value) {
            mock.asked = mock.asked.concat([key])
            return ""
        }
        function changeSetting(key, shown, value) {
            return mock.setSetting(key, value)
        }
    }

    Component {
        id: buttonKind

        SettingsButton {
            sioul: mock
            theme: testTheme
            view: "tasks"

            function openSettings(open, key) {
                show(open)
            }
        }
    }

    TestCase {
        name: "SettingsWritten"
        when: windowShown

        function panelOf(button) {
            for (let i = 0; i < button.children.length; i++) {
                if (button.children[i].item !== undefined && button.children[i].item !== null)
                    return button.children[i].item
            }
            return null
        }

        function test_rows_read_again_once_written_or_its_problem_said() {
            const button = createTemporaryObject(buttonKind, root)
            button.openSettings(true, "")
            tryVerify(() => panelOf(button) !== null && panelOf(button).opened, 2000)
            const panel = panelOf(button)
            tryVerify(() => panel.rows.length === 1, 2000)
            const before = mock.reads
            panel.save("row.one", true)
            compare(mock.asked, ["row.one"])
            compare(panel.problem, "", "nothing refused at once")
            wait(50)
            compare(mock.reads, before, "not read before it is written")
            mock.settingWritten("row.one", "")
            tryVerify(() => mock.reads > before, 2000, "read again once written")
            mock.settingWritten("row.one", "row.one: refused")
            compare(panel.problem, "row.one: refused", "its problem said")
        }
    }
}
