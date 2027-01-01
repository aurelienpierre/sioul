// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Devices ▸ this phone's card ▸ Calls (CallsSetup.qml): the call screening's own
// section, apart from do-not-disturb: its rows as calls.rs's `setup` gives
// them, each change sent back as "set" with its key and value, the page
// drawn again from the answer. On a stand-in for Sioul: no Sioul started,
// no profile read. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"
import "formwalk.js" as FormWalk

Item {
    id: root

    width: 412
    height: 2400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property var changes: []
        property string hidden: "voicemail"
        // This phone has a calls line of its own: the screening's two rows are that line's (`line_rows`).
        property bool lined: false
        property string lineHiddenWork: "rings"
        // Whether Android lets Sioul read the call history (`Calls.state`'s "history").
        property bool history: false
        function text(key) { return key }
        function textWith(key, name, value) { return key + "(" + value + ")" }
        function reminderOpened(link, a, b) {}
        function setup() {
            const choices = [{ value: "voicemail", label: "screening-rule-voicemail" }, { value: "work", label: "screening-rule-work" }, { value: "ring", label: "screening-rule-ring" }]
            return JSON.stringify({
                android: true,
                state: { api: 34, available: true, held: true, contacts: true, history: mock.history, table: true, emergency_at: 0 },
                moment: {},
                screening: {
                    title: "screening-title",
                    intro: "screening-intro",
                    hears: "screening-hears",
                    expecting: "screening-expecting",
                    // With a line, the line's switches in the screening's rows' place (review of rules-crud, S1).
                    rows: mock.lined ? [{ key: "line.twice", kind: "bool", label: "phone-calls-twice", help: "", value: true, choices: [] }] : [
                        { key: "screening.on", kind: "bool", label: "screening-on", help: "screening-on-help", value: true, choices: [] },
                        { key: "screening.hidden", kind: "choice", label: "screening-hidden", help: "screening-hidden-help", value: mock.hidden, choices: choices },
                    ],
                    line: !mock.lined ? null : {
                        said: "screening-line-named(Pixel)",
                        rows: ["unknown", "hidden"].map(row => ({
                            row: row,
                            label: "screening-" + row,
                            help: "",
                            cells: ["work", "day", "night", "busy"].map(when => ({
                                when: when,
                                label: "phone-calls-when-" + when,
                                value: row === "hidden" && when === "work" ? mock.lineHiddenWork : "voicemail",
                                choices: [{ value: "rings", label: "phone-calls-rings" }, { value: "voicemail", label: "phone-calls-voicemail" }].concat(when === "busy" ? [{ value: "usual", label: "phone-calls-usual" }] : []),
                            })),
                        })),
                    },
                },
            })
        }
        function callsSetup() { return mock.setup() }
        function callsSetupChange(verb, json) {
            const asked = JSON.parse(json)
            mock.changes = mock.changes.concat([[verb, asked]])
            if (verb === "set" && asked.key === "screening.hidden")
                mock.hidden = asked.value
            if (verb === "cell" && asked.row === "hidden" && asked.when === "work")
                mock.lineHiddenWork = asked.value
            if (verb === "ask-history")
                mock.history = true
            return mock.setup()
        }
    }

    Flickable {
        anchors.fill: parent
        contentHeight: setup.implicitHeight

        CallsSetup {
            id: setup

            width: root.width
            sioul: mock
            theme: testTheme
        }
    }

    TestCase {
        name: "CallsSetup"
        when: windowShown

        function all(item, test, into) {
            const found = into || []
            if (!item)
                return found
            if (test(item) && found.indexOf(item) < 0)
                found.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                all(kids[i], test, found)
            return found
        }

        // Typed in key by key, no field loses the keyboard, its words or its caret (formwalk.js).
        function test_typing_keeps_every_field() {
            setup.reload()
            compare(FormWalk.typingLost(this, 1, () => [setup]), [])
        }

        // The call history not read yet: said, with Android's question one press away; read, nothing said.
        function test_the_call_history_is_asked_for_once() {
            mock.changes = []
            mock.history = false
            setup.reload()
            const ask = () => all(setup, i => i.visible && i.text === "calls-setup-history-allow" && typeof i.clicked === "function")
            tryCompare(ask(), "length", 1)
            verify(all(setup, i => i.visible && i.text === "calls-setup-history-off").length === 1, "what is missing, said")
            mouseClick(ask()[0])
            compare(mock.changes.length, 1)
            compare(mock.changes[0][0], "ask-history")
            tryCompare(ask(), "length", 0)
            mock.changes = []
        }

        // A phone with its own calls line (the owner's word of 4 December 2026): numbers not in your
        // contacts and hidden numbers are that line's rows, four moments each, said in one line
        // naming the phone; the screening's own row is gone; a choice sends "cell".
        function test_a_line_s_rows_are_the_one_setting() {
            mock.changes = []
            mock.lined = true
            setup.reload()
            tryVerify(() => findChild(setup, "screening-cell-hidden-work") !== null)
            compare(findChild(setup, "screening-row-screening.hidden"), null, "the screening's own row is not shown")
            compare(findChild(setup, "screening-row-screening.on"), null, "nor its switch, which decides nothing on this phone")
            const said = findChild(setup, "screening-line-said")
            verify(said.visible && said.text === "screening-line-named(Pixel)")
            const twice = findChild(setup, "screening-row-line.twice")
            verify(twice !== null, "the line's switch in its place")
            tryVerify(() => said.mapToItem(setup, 0, 0).y < twice.mapToItem(setup, 0, 0).y, 5000, "the line said first, above every setting it holds")
            twice.save("line.twice", false, true)
            compare(JSON.stringify(mock.changes[0]), JSON.stringify(["set", { key: "line.twice", value: false }]))
            mock.changes = []
            for (const when of ["work", "day", "night", "busy"])
                verify(findChild(setup, "screening-cell-unknown-" + when) !== null, when)
            const box = findChild(setup, "screening-cell-hidden-work")
            compare(box.currentIndex, 0, "Rings")
            compare(findChild(setup, "screening-cell-hidden-busy").count, 3, "while busy, As usual too")
            box.currentIndex = 1
            box.activated(1)
            compare(mock.changes.length, 1)
            compare(JSON.stringify(mock.changes[0]), JSON.stringify(["cell", { row: "hidden", when: "work", value: "voicemail" }]))
            tryCompare(findChild(setup, "screening-cell-hidden-work"), "currentIndex", 1)
            mock.lined = false
            mock.changes = []
            setup.reload()
            tryVerify(() => findChild(setup, "screening-row-screening.hidden") !== null)
            verify(!findChild(setup, "screening-line-said").visible)
        }

        function test_the_screening_s_rows_are_drawn_and_saved_through_the_page() {
            tryVerify(() => findChild(setup, "screening-row-screening.hidden") !== null)
            const on = findChild(setup, "screening-row-screening.on")
            const hidden = findChild(setup, "screening-row-screening.hidden")
            verify(on !== null && hidden !== null, "both rows drawn")
            compare(hidden.setting.value, "voicemail")
            verify(hidden.width <= root.width, "within the phone's width")
            // A choice: "set", its key and value; the page drawn again from the answer.
            hidden.save("screening.hidden", "work", "voicemail")
            compare(mock.changes.length, 1)
            compare(mock.changes[0][0], "set")
            compare(mock.changes[0][1].key, "screening.hidden")
            compare(mock.changes[0][1].value, "work")
            tryCompare(findChild(setup, "screening-row-screening.hidden").setting, "value", "work")
            // A switch: its key and a boolean.
            on.save("screening.on", false, true)
            compare(mock.changes[1][1].key, "screening.on")
            compare(mock.changes[1][1].value, false)
        }
    }
}
