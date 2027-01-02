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
// just turned never turns back for a moment. Asked another question (another
// folder), its own answer last made shows at once, or nothing: never the
// previous question's. `known`: an answer came. `fresh`: a form filled once from
// its answer never takes the one last made, which may be older than what was
// written since.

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
    property bool fresh: false
    readonly property bool known: asked.text !== ""
    // The question `text` answers ("" none): another question's answer is never kept as this one's.
    property string textKey: ""

    signal arrived(string text)

    function take(answer, key) {
        if (answer === "")
            return
        asked.textKey = key
        asked.text = answer
        asked.arrived(answer)
    }

    // Asked again after a write the page waits on (PendingSettings.qml): its answer comes even
    // when it did not change, so that a value asked is let go (review 12 R12-5).
    function againSaid() {
        asked.again(true)
    }

    function again(said) {
        if (typeof asked.sioul.ask !== "function") {
            if (asked.direct !== null)
                asked.take(asked.direct(), asked.kind + " " + asked.args)
            return
        }
        if (asked.kind === "")
            return
        const key = asked.kind + " " + asked.args
        const kept = said === true && typeof asked.sioul.askSaid === "function" ? asked.sioul.askSaid(asked.kind, asked.args) : asked.sioul.ask(asked.kind, asked.args)
        // Another question than the one shown (the sharing's folder A, then B, then A): its own
        // answer last made, at once, or nothing known; asked.rs says an answer again only when it
        // changed, so waiting would keep the other question's answer (review of 0.2.6).
        if (asked.textKey !== key) {
            asked.text = ""
            asked.textKey = key
            if (!asked.fresh)
                asked.take(kept, key)
        } else if (asked.text === "" && !asked.fresh) {
            asked.take(kept, key)
        }
    }

    readonly property Connections heard: Connections {
        target: asked.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (key === asked.kind + " " + asked.args)
                asked.take(answer, key)
        }
    }
}
