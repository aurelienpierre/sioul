// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Sharing's acts that wait for the exchange running (a part
// switched, the folders that never travel, a store confirmed gone or taken
// out, a device's files removed, the sharing stopped), asked off the window's
// thread (`shareAct`, one after the other; answered by `shareActed`): each
// answer, what went wrong or "", goes to the `then` given with its act. A
// stand-in for Sioul without `shareAct` (the window's tests) is asked through
// its old door, at once.

import QtQuick

QtObject {
    id: acts

    required property var sioul
    // The acts asked and not answered yet, by token: what to do with the answer.
    property var waiting: ({})
    property int made: 0

    function act(name, args, door, then) {
        if (typeof acts.sioul.shareAct !== "function") {
            then(door())
            return
        }
        acts.made += 1
        const token = "share " + name + " " + acts.made + " " + Date.now()
        acts.waiting[token] = then
        acts.sioul.shareAct(token, name, JSON.stringify(args || {}))
    }

    readonly property Connections heard: Connections {
        target: acts.sioul
        ignoreUnknownSignals: true

        function onShareActed(token, problem) {
            const then = acts.waiting[token]
            if (then === undefined)
                return
            delete acts.waiting[token]
            then(problem)
        }
    }
}
