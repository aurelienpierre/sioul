// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Sharing's acts that wait for the exchange running (a part
// switched, a folder that never travels added or taken out, a store
// confirmed gone or taken out, a device's files removed, the sharing
// stopped), asked off the window's thread (`shareAct`, one after the other;
// answered by `shareActed`): each answer, what went wrong or "", goes to the
// `then` given with its act. While an act waits, `busy` says so to its
// control, which waits too, and `asked` gives what it asked (a part's switch
// shows the value asked until the answer). A problem is said in the status
// line by Rust, always in sight (review 100 R100-1), but by a host that says
// it right under the control that asked and is on screen (`hears`: the
// Porch's withheld card), which tells Rust so (`shareHeard`, R97-13). A
// stand-in for Sioul without `shareAct` (the window's tests) is asked through
// its old door, at once, its problem said in the status line the same way.

import QtQuick

QtObject {
    id: acts

    required property var sioul
    // The acts asked and not answered yet, by token: what to do with the answer (not bound).
    property var waiting: ({})
    // The same acts, by token: {name, key, args}, replaced whole at each change so that what
    // a control binds on them follows (`busy`, `asked`; review 97 R97-3).
    property var asking: ({})
    // How many acts wait for their answer.
    readonly property int pending: Object.keys(acts.asking).length
    // Whether its host says an answer's problem right under the control that asked, in sight
    // (the Porch's withheld card while the Porch shows): the status line then says nothing.
    // Every other host leaves it to the status line (R100-1).
    property bool hears: false
    property int made: 0

    // An act's own control: its name, and what it acts on (a part, a store, a file, a device,
    // a folder), read from its arguments.
    function keyOf(args) {
        const a = args || {}
        return String(a.part || a.store || a.file || a.id || a.folder || "")
    }

    // Whether an act `name` waits for its answer, on `key` when given.
    function busy(name, key) {
        return Object.values(acts.asking).some(a => a.name === name && (key === undefined || a.key === String(key)))
    }

    // The arguments of the newest act `name` on `key` waiting, or null: what a control shows meanwhile.
    function asked(name, key) {
        const found = Object.values(acts.asking).filter(a => a.name === name && a.key === String(key))
        return found.length > 0 ? found[found.length - 1].args : null
    }

    function act(name, args, door, then) {
        if (typeof acts.sioul.shareAct !== "function") {
            const problem = door()
            if (problem !== "" && !acts.hears && acts.sioul.status !== undefined)
                acts.sioul.status = problem
            then(problem)
            return
        }
        acts.made += 1
        const token = "share " + name + " " + acts.made + " " + Date.now()
        acts.waiting[token] = then
        const asking = Object.assign({}, acts.asking)
        asking[token] = { name: name, key: acts.keyOf(args), args: args || {} }
        acts.asking = asking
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
            // Heard while the signal is said: Rust leaves the status line alone (R97-13, R100-1).
            if (acts.hears && typeof acts.sioul.shareHeard === "function")
                acts.sioul.shareHeard(token)
            const asking = Object.assign({}, acts.asking)
            delete asking[token]
            acts.asking = asking
            then(problem)
        }
    }
}
