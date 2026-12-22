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
        // What the files hold: changed only once written (`write`), as the settings' writer does.
        property var stored: ({ "row.one": false, "row.two": false })
        // The changes asked, not written yet: [key, value].
        property var waiting: []
        signal settingWritten(string key, string problem)
        signal answered(string key, string answer)

        // The writer writes the oldest change waiting, then tells it.
        function writeNext() {
            const [key, value] = mock.waiting[0]
            mock.waiting = mock.waiting.slice(1)
            mock.stored = Object.assign({}, mock.stored, { [key]: value })
            mock.settingWritten(key, "")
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
        function settings(view) {
            mock.reads += 1
            const row = key => ({ key: key, kind: "bool", label: key, help: "", value: mock.stored[key], choices: [], group: "Group", section: "", min: 0, max: 0, step: 1, unit: "" })
            return JSON.stringify([row("row.one"), row("row.two")])
        }
        function setSetting(key, value) {
            mock.asked = mock.asked.concat([key])
            mock.waiting = mock.waiting.concat([[key, JSON.parse(value)]])
            return ""
        }
        function changeSetting(key, shown, value) {
            return mock.setSetting(key, value)
        }
    }

    // Spam filter's and the pause's own switches (review 10 R10-3), on a stand-in whose status
    // follows only what was written.
    QtObject {
        id: own

        property var stored: ({ "spam.train_here": false, "spam.train_network": "any", "pause.gnome": false })
        property var waiting: []
        property int reads: 0
        signal settingWritten(string key, string problem)

        function text(key) {
            return key
        }
        function spamStatus() {
            own.reads += 1
            return JSON.stringify({ trains: true, train_about: "", train_named: [], table: "", measured: "", refused: "", running: false, stopping: false, progress: "", fraction: -1, ended: "", by_itself: own.stored["spam.train_here"], by_itself_here: true, by_itself_line: "", unmetered: own.stored["spam.train_network"] === "unmetered", last: [], corpus: [], outside: [] })
        }
        function pauseSetup() {
            own.reads += 1
            return JSON.stringify({ on: true, line: "", consent: "Yes", offers: [{ key: "desktop", label: "Desktop" }], gnome: own.stored["pause.gnome"], forgettable: false })
        }
        function setSetting(key, value) {
            own.waiting = own.waiting.concat([[key, JSON.parse(value)]])
            return ""
        }
        function writeNext() {
            const [key, value] = own.waiting[0]
            own.waiting = own.waiting.slice(1)
            own.stored = Object.assign({}, own.stored, { [key]: value })
            own.settingWritten(key, "")
        }
    }

    Component {
        id: spamKind

        SpamFilter {
            sioul: own
            theme: testTheme
            width: 600
        }
    }

    Component {
        id: pauseKind

        PauseSetup {
            sioul: own
            theme: testTheme
            width: 600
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
            tryVerify(() => panel.rows.length === 2, 2000)
            mock.asked = []
            mock.waiting = []
            const before = mock.reads
            panel.save("row.one", true)
            compare(mock.asked, ["row.one"])
            compare(panel.problem, "", "nothing refused at once")
            wait(50)
            compare(mock.reads, before, "not read before it is written")
            mock.writeNext()
            tryVerify(() => mock.reads > before, 2000, "read again once written")
            mock.settingWritten("row.other.page", "refused elsewhere")
            compare(panel.problem, "", "another page's key is not this panel's (R10-14)")
            panel.save("row.one", false)
            mock.waiting = []
            mock.settingWritten("row.one", "row.one: refused")
            compare(panel.problem, "row.one: refused", "its problem said")
            mock.stored = { "row.one": false, "row.two": false }
        }

        function named(item, test) {
            if (test(item))
                return item
            for (let i = 0; i < item.children.length; i++) {
                const inside = named(item.children[i], test)
                if (inside)
                    return inside
            }
            return null
        }

        // Spam filter's « by itself » and its network, and the pause's GNOME yes: on at once, never
        // back off while written, nor when the status is read again meanwhile (its visibility),
        // read again once written (review 10 R10-3: they read back at once and stayed wrong).
        function test_spam_and_pause_switches_never_flick_back() {
            own.waiting = []
            own.stored = { "spam.train_here": false, "spam.train_network": "any", "pause.gnome": false }
            const spam = createTemporaryObject(spamKind, root)
            const toggle = named(spam, i => i instanceof Switch)
            verify(toggle !== null && !toggle.checked)
            // As a press does: the box turned, then `toggled`.
            toggle.toggle()
            toggle.toggled()
            verify(toggle.checked, "on at once")
            spam.read(own.spamStatus())
            verify(toggle.checked, "a reading meanwhile lays the press over it")
            const unmetered = named(spam, i => i.objectName === "spamNetwork-unmetered")
            unmetered.toggle()
            unmetered.toggled()
            verify(unmetered.checked && spam.shown.unmetered, "the network at once")
            const reads = own.reads
            own.writeNext()
            own.writeNext()
            verify(own.reads > reads, "read again once written")
            verify(toggle.checked && unmetered.checked, "as written")
            const pause = createTemporaryObject(pauseKind, root)
            const box = named(pause, i => i.text === "Yes" && i.checkable === true)
            verify(box !== null && !box.checked)
            box.toggle()
            box.toggled()
            verify(box.checked, "on at once")
            pause.reload()
            verify(box.checked, "still on while written")
            const before = own.reads
            own.writeNext()
            verify(box.checked && pause.gnomeAsked === null, "read back on")
            compare(own.reads - before, 1, "one reading per write, never two (review 12 R12-10)")
        }

        // Two presses, the first written while the second waits: the second stays shown, never
        // the first's value for a moment (review 11 R11-10).
        function test_two_presses_never_flick_back() {
            own.waiting = []
            own.stored = { "spam.train_here": false, "spam.train_network": "any", "pause.gnome": false }
            const spam = createTemporaryObject(spamKind, root)
            const toggle = named(spam, i => i instanceof Switch)
            toggle.toggle()
            toggle.toggled()
            toggle.toggle()
            toggle.toggled()
            verify(!toggle.checked, "off, the second press")
            own.writeNext()
            verify(!toggle.checked, "the first written (on): the second still shown")
            own.writeNext()
            verify(!toggle.checked && Object.keys(spam.asked).length === 0, "the second written: let go")
            const pause = createTemporaryObject(pauseKind, root)
            const box = named(pause, i => i.text === "Yes" && i.checkable === true)
            box.toggle()
            box.toggled()
            box.toggle()
            box.toggled()
            own.writeNext()
            verify(!box.checked && pause.gnomeAsked === false, "the first written: the second still shown")
            own.writeNext()
            verify(!box.checked && pause.gnomeAsked === null, "the second written: let go")
        }

        // The places' names (the title bar's button, F9, the rail's handle) show the press at once and
        // keep it until written (review 10 R10-4): main.qml is not made in a test, so its code is read.
        function test_the_places_names_follow_the_press_at_once() {
            const request = new XMLHttpRequest()
            request.open("GET", Qt.resolvedUrl("../../qml/main.qml"), false)
            request.send()
            const code = request.responseText
            const toggle = code.slice(code.indexOf("function togglePlaces("), code.indexOf("function togglePlaces(") + 1200)
            verify(/readonly property bool placesNamed: window\.placesNamedAsked !== null \? window\.placesNamedAsked/.test(code), "the press first")
            verify(toggle.indexOf("window.placesNamedAsked = named") >= 0 && toggle.indexOf("window.placesNamedAsked = named") < toggle.indexOf("sioul.setSetting(\"places_named\""), "set before the write is asked")
            verify(/problem !== "" \|\| read === window\.placesNamedAsked\)\s*window\.placesNamedAsked = null/.test(code), "let go once written as last asked, or refused")
            verify(/folded: !window\.placesNamed\b/.test(code), "the rail's handle reads the same")
        }

        function switchOf(panel, key) {
            const found = item => {
                if (item.objectName === "setting:" + key)
                    return item
                for (let i = 0; i < item.children.length; i++) {
                    const inside = found(item.children[i])
                    if (inside)
                        return inside
                }
                return null
            }
            const row = found(panel.contentItem)
            if (row === null)
                return null
            const toggle = item => {
                if (item.objectName === "settingSwitch")
                    return item
                for (let i = 0; i < item.children.length; i++) {
                    const inside = toggle(item.children[i])
                    if (inside)
                        return inside
                }
                return null
            }
            return toggle(row)
        }

        // A switch tapped shows its new value at once and never flicks back while its change
        // is written (the writer held: the sharing's lock), nor when another key's write makes
        // the rows read again before its own lands (review 10 R10-4); a refusal shows the files'.
        function test_a_switch_tapped_never_flicks_back() {
            mock.stored = { "row.one": false, "row.two": false }
            mock.waiting = []
            const button = createTemporaryObject(buttonKind, root)
            button.openSettings(true, "")
            tryVerify(() => panelOf(button) !== null && panelOf(button).opened, 2000)
            const panel = panelOf(button)
            tryVerify(() => switchOf(panel, "row.two") !== null, 2000)
            mouseClick(switchOf(panel, "row.one"))
            verify(switchOf(panel, "row.one").checked, "on at once")
            mouseClick(switchOf(panel, "row.two"))
            verify(switchOf(panel, "row.two").checked, "the second on at once")
            wait(100)
            verify(switchOf(panel, "row.one").checked && switchOf(panel, "row.two").checked, "still on while nothing is written")
            const reads = mock.reads
            mock.writeNext()
            tryVerify(() => mock.reads > reads, 2000, "read again once the first is written")
            wait(50)
            verify(switchOf(panel, "row.one").checked, "the first, read back on")
            verify(switchOf(panel, "row.two").checked, "the second still on, its change on its way")
            mock.writeNext()
            tryVerify(() => mock.reads > reads + 1, 2000)
            wait(50)
            verify(switchOf(panel, "row.two").checked, "read back on")
            // Refused once written: the files' value, off again.
            mouseClick(switchOf(panel, "row.one"))
            verify(!switchOf(panel, "row.one").checked)
            mock.waiting = []
            mock.settingWritten("row.one", "refused")
            tryVerify(() => switchOf(panel, "row.one").checked, 2000, "back to what the files hold")
        }
    }
}
