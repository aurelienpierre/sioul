// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A folder's row in Settings (SettingRow.qml's "folder" kind), on a stand-in
// for Sioul: a folder of yours outside Sioul's own says nothing more; one
// inside Sioul's own says, under the row, what that gains and what it loses
// (docs/store.md, "Your folders inside Sioul's"); the folder is saved either
// way. Made-up paths. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 700
    height: 500

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""

        function text(key) {
            return key
        }
        // Inside Sioul's own folders (made-up): the trade-off said.
        function folderSealed(folder) {
            return folder.indexOf("/.local/share/sioul/") >= 0 ? "storage-sealed-tradeoff" : ""
        }
    }

    property var saved: []
    property var setting: ({ key: "papers.folder", kind: "folder", label: "Papers' folder", help: "", value: "/stand-in/Documents/Papers" })

    SettingRow {
        id: row

        width: parent.width
        setting: root.setting
        sioul: mock
        theme: testTheme
        onSave: (key, value, shown) => root.saved = root.saved.concat([[key, value]])
    }

    TestCase {
        name: "SettingFolder"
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

        function init() {
            root.saved = []
        }

        function test_a_folder_outside_says_nothing_more() {
            root.setting = { key: "papers.folder", kind: "folder", label: "Papers' folder", help: "", value: "/stand-in/Documents/Papers" }
            const said = find(row, "settingFolderSealed")
            verify(said !== null)
            verify(!said.visible, "outside Sioul's folders: in clear, nothing to say")
        }

        // A folder's row with named places beside it (where invoices marked for health go):
        // one of them chosen and saved, the folder's line hidden; a folder of yours shows it,
        // the last entry; « A folder of yours… » chosen and cancelled leaves it as it was.
        function test_a_folder_or_one_of_a_few_places() {
            const choices = [{ value: "", label: "Not said yet" }, { value: "same", label: "As the others" }, { value: "none", label: "Nowhere" }]
            root.setting = { key: "invoice.care_folder", kind: "folder", label: "Invoices marked for health go into", help: "", value: "/stand-in/Care", choices: choices }
            const pick = find(row, "settingFolderChoice")
            verify(pick !== null && pick.visible)
            compare(pick.count, 4, "the places and a folder of yours")
            compare(pick.currentIndex, 3, "a folder of yours")
            verify(find(row, "settingFolderLine").visible, "its line shown")
            root.setting = { key: "invoice.care_folder", kind: "folder", label: "Invoices marked for health go into", help: "", value: "", choices: choices }
            compare(find(row, "settingFolderChoice").currentIndex, 0)
            verify(!find(row, "settingFolderLine").visible, "no folder to show")
            find(row, "settingFolderChoice").activated(2)
            compare(JSON.stringify(root.saved), JSON.stringify([["invoice.care_folder", "none"]]))
            // A plain folder row offers no places.
            root.setting = { key: "papers.folder", kind: "folder", label: "Papers' folder", help: "", value: "/stand-in/Documents/Papers" }
            verify(!find(row, "settingFolderChoice").visible && find(row, "settingFolderLine").visible)
        }

        function test_a_folder_inside_sioul_s_says_what_is_gained_and_lost() {
            root.setting = { key: "papers.folder", kind: "folder", label: "Papers' folder", help: "", value: "/stand-in/.local/share/sioul/Papers" }
            const said = find(row, "settingFolderSealed")
            verify(said !== null && said.visible)
            compare(said.text, "storage-sealed-tradeoff")
        }
    }
}
