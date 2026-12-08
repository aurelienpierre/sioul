// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a page reads, made off the window's thread (Asked.qml; issue #4: on a
// slow Windows computer Settings held the window grey for a minute; issue #6:
// Accounts said "No account yet" before its list came). The answer last made
// is shown at once the first time; nothing shown, Settings says it is reading,
// never that there is nothing; once something is shown it stays until the new
// answer comes, so that a switch just turned never turns back for a moment;
// another question's answer is not taken. Fiction only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 600
    height: 400

    // The backend's `ask` and `answered`, by hand: `kept` by key, the asks made.
    QtObject {
        id: backend

        property var kept: ({})
        property var asks: []

        signal answered(string key, string answer)

        function ask(kind, args) {
            backend.asks = backend.asks.concat([kind + " " + args])
            return backend.kept[kind + " " + args] || ""
        }
        function text(key) {
            return key
        }
    }

    Asked {
        id: rows

        sioul: backend
        kind: "settings-parameters"
    }

    property var arrived: []
    Connections {
        target: rows

        function onArrived(text) {
            root.arrived = root.arrived.concat([text])
        }
    }

    // As asked.rs (review of 0.2.6): the answer last made for a key at once; `answered`
    // only when it changed.
    QtObject {
        id: likeRust

        signal answered(string key, string answer)
        property var kept: ({})
        function ask(kind, args) {
            const key = kind + " " + args
            const before = likeRust.kept[key] || ""
            const made = "status of [" + args + "]"
            Qt.callLater(() => {
                if (likeRust.kept[key] !== made) {
                    likeRust.kept[key] = made
                    likeRust.answered(key, made)
                }
            })
            return before
        }
    }

    Asked {
        id: status

        sioul: likeRust
        kind: "share-status"
    }

    TestCase {
        name: "Asked"
        when: windowShown

        function init() {
            backend.kept = {}
            backend.asks = []
            rows.text = ""
            root.arrived = []
        }

        // Review of 0.2.6: Settings ▸ sharing's folder A, then B, then A again shows A's state, not B's.
        function test_a_key_asked_again_shows_its_own_answer() {
            status.args = "A"
            status.again()
            tryCompare(status, "text", "status of [A]")
            status.args = "B"
            status.again()
            tryCompare(status, "text", "status of [B]")
            status.args = "A"
            status.again()
            tryCompare(status, "text", "status of [A]", 1000, "A asked again: A's answer, not B's")
        }

        function test_nothing_known_until_the_answer_comes() {
            rows.again()
            compare(backend.asks, ["settings-parameters "])
            verify(!rows.known, "nothing yet: 'Reading…', never 'nothing'")
            compare(root.arrived.length, 0)
            backend.answered("settings-parameters ", "[1]")
            verify(rows.known)
            compare(rows.text, "[1]")
            compare(root.arrived, ["[1]"])
        }

        function test_the_last_answer_shows_at_once_the_first_time() {
            backend.kept = { "settings-parameters ": "[\"kept\"]" }
            rows.again()
            compare(rows.text, "[\"kept\"]")
            compare(root.arrived, ["[\"kept\"]"])
        }

        function test_what_is_shown_stays_until_the_new_answer() {
            backend.answered("settings-parameters ", "[\"on\"]")
            // A switch turned: the rows asked again; the answer kept from before is older than what shows.
            backend.kept = { "settings-parameters ": "[\"off\"]" }
            rows.again()
            compare(rows.text, "[\"on\"]", "never back to the older answer for a moment")
            backend.answered("settings-parameters ", "[\"on\",\"new\"]")
            compare(rows.text, "[\"on\",\"new\"]")
        }

        function test_another_question_s_answer_is_not_taken() {
            backend.answered("settings-accounts ", "[\"accounts\"]")
            backend.answered("devices ", "{}")
            verify(!rows.known)
            compare(root.arrived.length, 0)
        }

        // A page's ⚙ opened before any answer (SettingsPanel.qml): it opens at once, says it is
        // reading, then shows its rows when they come.
        function test_a_settings_panel_says_it_is_reading_then_shows_its_rows() {
            const panel = createTemporaryObject(panelMaker, root)
            verify(panel !== null)
            panel.open()
            tryVerify(() => panel.opened)
            compare(panelBackend.asks, ["settings-mail "])
            const reading = findChild(panel.contentItem, "settingsReading")
            verify(reading !== null)
            verify(reading.visible)
            compare(reading.text, "settings-reading")
            compare(panel.rows.length, 0)
            panelBackend.answered("settings-mail ", JSON.stringify([{ key: "mail.threads", kind: "bool", label: "By conversation", help: "", value: false, choices: [], group: "", section: "", min: 0, max: 0, step: 1, unit: "" }]))
            verify(!reading.visible)
            compare(panel.rows.length, 1)
            tryVerify(() => findChild(panel.contentItem, "setting:mail.threads") !== null)
        }
    }

    Theme {
        id: testTheme
    }

    QtObject {
        id: panelBackend

        property var asks: []

        signal answered(string key, string answer)
        signal leaveSpamFound(string found)

        function ask(kind, args) {
            panelBackend.asks = panelBackend.asks.concat([kind + " " + args])
            return ""
        }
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
    }

    Component {
        id: panelMaker

        SettingsPanel {
            sioul: panelBackend
            theme: testTheme
            view: "mail"
        }
    }
}
