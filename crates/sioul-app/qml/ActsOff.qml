// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Acts whose answer the window waits for, made off the window's thread by the
// Porch's and the mailbox's acts' worker (`actOff`, answered by `actedOff`):
// a conflict answered, an overlap set aside, the spam card put away, a step
// brought back. Each answer, the JSON its old door gave, goes to the `then`
// given with its act, once. A stand-in for Sioul without `actOff` (the
// window's tests) is asked through the act's old door, at once.

import QtQuick

QtObject {
    id: acts

    required property var sioul
    // The acts asked and not answered yet, by token: what to do with the answer.
    property var waiting: ({})
    property int made: 0

    // `door`: the old door, giving the same JSON (a stand-in's); `then(answer)`: the answer parsed.
    function act(name, args, door, then) {
        if (!acts.sioul)
            return
        if (typeof acts.sioul.actOff !== "function") {
            acts.answer(door(), then)
            return
        }
        acts.made += 1
        const token = "off " + name + " " + acts.made + " " + Date.now() + " " + Math.random().toString(36).slice(2)
        acts.waiting[token] = then
        acts.sioul.actOff(token, name, JSON.stringify(args || {}))
    }

    function answer(text, then) {
        let parsed = {}
        try {
            parsed = JSON.parse(text || "{}") || {}
        } catch (e) {
            parsed = {}
        }
        if (then)
            then(parsed)
    }

    readonly property Connections heard: Connections {
        // Not given yet (its owner being made): none, never undefined.
        target: acts.sioul || null
        ignoreUnknownSignals: true

        function onActedOff(token, answer) {
            const then = acts.waiting[token]
            if (then === undefined)
                return
            delete acts.waiting[token]
            acts.answer(answer, then)
        }
    }
}
