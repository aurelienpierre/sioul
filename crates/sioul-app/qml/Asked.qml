// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a part of a page reads, made off the window's thread (`sioul.ask`,
// asked.rs; docs/store.md, "Threads"): a setting's rows, the devices, the
// sharing's state. On Windows the reads behind Settings (every task list, the
// keyring, the sealed files, another Sioul holding their locks) held the whole
// window grey for a minute (issue #4): the page shows at once, and each part
// fills in when its answer comes.
//
// `again()` asks; `arrived(text)` says the answer. The answer last made for the
// same question is given at once the first time, while nothing is shown yet;
// later, what is shown stays until the new answer comes, so that a switch you
// just turned never turns back for a moment. `known`: an answer came.

import QtQuick

QtObject {
    id: asked

    required property var sioul
    // What is asked ("settings-parameters", "devices"…; `ask` in backend.rs).
    property string kind: ""
    // What is asked of it, as text ("" most often).
    property string args: ""
    // The last answer, "" until one came.
    property string text: ""
    // What reads the same on the window's thread, for a stand-in of the backend
    // without `ask` (the window's tests): its answer taken at each ask.
    property var direct: null
    readonly property bool known: asked.text !== ""

    signal arrived(string text)

    function take(answer) {
        if (answer === "")
            return
        asked.text = answer
        asked.arrived(answer)
    }

    function again() {
        if (typeof asked.sioul.ask !== "function") {
            if (asked.direct !== null)
                asked.take(asked.direct())
            return
        }
        if (asked.kind === "")
            return
        const kept = asked.sioul.ask(asked.kind, asked.args)
        if (asked.text === "")
            asked.take(kept)
    }

    readonly property Connections heard: Connections {
        target: asked.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (key === asked.kind + " " + asked.args)
                asked.take(answer)
        }
    }
}
