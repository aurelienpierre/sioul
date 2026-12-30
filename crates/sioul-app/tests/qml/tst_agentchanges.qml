// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ AI agents ▸ What agents changed… (AgentChangesPopup.qml): each
// change with what the window said and when, Undo only where it can still be,
// one Undo at a time, its answer said and the list read again. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1000
    height: 800

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string status: ""
        property var undone: []
        property int reads: 0
        property var rows: []

        signal answered(string key, string answer)
        signal thingWritten(string token, string answer)

        function text(key) {
            return key
        }
        function ask(kind, args) {
            mock.reads += 1
            Qt.callLater(() => mock.answered(kind + " " + args, JSON.stringify(mock.rows)))
            return ""
        }
        function agentUndo(token, json) {
            mock.undone = mock.undone.concat([{ token: token, asked: JSON.parse(json) }])
        }
    }

    Button {
        id: door

        x: 40
        y: 40
        text: "open"
    }

    AgentChangesPopup {
        id: popup

        sioul: mock
        theme: testTheme
        anchor: door
        below: true
    }

    TestCase {
        name: "AgentChanges"
        when: windowShown

        function all(item, name) {
            let found = []
            for (const child of item.children || []) {
                if (child.objectName === name && child.visible)
                    found.push(child)
                found = found.concat(all(child, name))
            }
            return found
        }

        function init() {
            mock.undone = []
            mock.status = ""
            mock.reads = 0
            mock.rows = [
                { at: 3000, line: "An AI agent changed the task <b>Garden</b>.", when: "2026-12-30 15:02", undo: true },
                { at: 2000, line: "An AI agent moved a message.", when: "2026-12-30 14:00", undo: false },
                { at: 1000, line: "An AI agent added an event.", when: "2026-12-29 09:30", undo: true }
            ]
            popup.open()
            tryCompare(popup, "opened", true)
            tryVerify(() => all(popup.column, "agentChange").length === 3)
        }
        function cleanup() {
            popup.close()
            tryCompare(popup, "visible", false)
        }

        function test_undo_only_where_it_can_be_and_one_at_a_time() {
            const undos = all(popup.column, "agentChangeUndo")
            compare(undos.length, 2)
            undos[0].clicked()
            compare(mock.undone.map(u => u.asked), [{ at: 3000, line: "An AI agent changed the task <b>Garden</b>." }])
            verify(!all(popup.column, "agentChangeUndo")[1].enabled, "one at a time")
            mock.thingWritten("another", "{}")
            verify(popup.pending !== "", "another's answer is not its own")
            mock.rows = mock.rows.map(r => Object.assign({}, r, { undo: r.at === 1000 }))
            const before = mock.reads
            mock.thingWritten(mock.undone[0].token, JSON.stringify({ kind: "agent-undo", problem: "" }))
            compare(mock.status, "agent-changes-undone")
            verify(mock.reads > before, "read again")
            tryVerify(() => all(popup.column, "agentChangeUndo").length === 1)
        }

        function test_too_late_is_said() {
            all(popup.column, "agentChangeUndo")[1].clicked()
            mock.thingWritten(mock.undone[0].token, JSON.stringify({ kind: "agent-undo", problem: "Too late to undo: it is done." }))
            compare(mock.status, "Too late to undo: it is done.")
            compare(popup.pending, "")
        }

        function test_nothing_changed() {
            popup.close()
            tryCompare(popup, "visible", false)
            mock.rows = []
            popup.open()
            tryVerify(() => all(popup.column, "agentChange").length === 0)
            compare(findChild(popup.column, "agentChangesAbout").text, "agent-changes-none")
        }
    }
}
