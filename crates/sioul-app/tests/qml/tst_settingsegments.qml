// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Display ▸ Rows of the lists ▸ Preset (SettingRow.qml's
// "segments" kind; the mail rows' design, accepted 16 December 2026): « Sobre »
// and « Détaillé » as two buttons side by side, the one the value names lit,
// none once a setting changed by hand; a press saves its choice. Run by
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
        id: testTheme
    }

    QtObject {
        id: mock

        property string copied: ""
        property string status: ""

        function text(key) {
            return key
        }
        function copyText(words) {
            mock.copied = words
            return true
        }
    }

    property var saved: []
    property var setting: ({ key: "rows.preset", kind: "segments", label: "Preset", help: "", value: "sober", choices: [{ value: "sober", label: "Sober" }, { value: "detailed", label: "Detailed" }] })

    SettingRow {
        id: row

        width: parent.width
        setting: root.setting
        // In Settings, whose own pending values hold what was asked (PendingSettings.qml): the
        // row keeps none of its own (review 12 R12-5).
        pending: ({})
        sioul: mock
        theme: testTheme
        onSave: (key, value, shown) => root.saved = root.saved.concat([[key, value]])
    }

    // Words to take elsewhere (Settings ▸ AI agents, the command that connects a program).
    SettingRow {
        id: words

        y: 150
        width: parent.width
        setting: ({ key: "connect.claude-code", kind: "copy", label: "Connect Claude Code", help: "", value: "claude mcp add --scope user sioul -- sioul mcp", choices: [] })
        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "SettingSegments"
        when: windowShown

        function find(item, name) {
            if (!item)
                return null
            if (item.objectName === name)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], name)
                if (found)
                    return found
            }
            if (item.contentItem && item.contentItem !== item) {
                const inside = find(item.contentItem, name)
                if (inside)
                    return inside
            }
            return null
        }

        function test_the_preset_s_buttons() {
            root.saved = []
            tryVerify(() => find(row, "segment:sober") !== null)
            const sober = find(row, "segment:sober")
            const detailed = find(row, "segment:detailed")
            verify(sober.checked && !detailed.checked, "« Sobre » lit by default")
            detailed.clicked()
            compare(root.saved, [["rows.preset", "detailed"]])
            root.setting = Object.assign({}, root.setting, { value: "detailed" })
            tryVerify(() => detailed.checked && !sober.checked)
            root.setting = Object.assign({}, root.setting, { value: "" })
            tryVerify(() => !detailed.checked && !sober.checked, 2000, "set by hand: neither lit")
        }

        function test_words_to_take_elsewhere_are_shown_whole_and_copied() {
            tryVerify(() => find(words, "copyIt") !== null)
            const shown = find(words, "copyWords")
            compare(shown.text, words.setting.value)
            verify(shown.readOnly && shown.width > 200)
            find(words, "copyIt").clicked()
            compare([mock.copied, mock.status], [words.setting.value, "ui-copied"])
        }
    }
}
