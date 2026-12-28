// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ Sharing's acts that wait for the exchange running (a part
// switched, a folder that never travels added or taken out, a store
// confirmed gone or taken out, a device's files removed, the sharing
// stopped), asked off the window's thread (`shareAct`, one after the other;
// answered by `shareActed`): each answer, what went wrong or "", goes to the
// `then` given with its act. While an act waits, `busy` says so to its
// control, which waits too, and `asked` gives what it asked (a part's switch
// shows the value asked until the answer). A problem is said once (review 97
// R97-13): its host shown, in the host's own line (`shareHeard` tells Rust,
// which then says nothing); its host hidden or gone, in the status line by
// Rust, so that a panel closed meanwhile loses nothing. A stand-in for Sioul
// without `shareAct` (the window's tests) is asked through its old door, at
// once.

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
    // Whether its host is on screen: an answer's problem is then said in the host's line alone.
    property bool shown: true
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
            then(door())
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
            // Heard while the signal is said: Rust leaves the status line alone (R97-13).
            if (acts.shown && typeof acts.sioul.shareHeard === "function")
                acts.sioul.shareHeard(token)
            const asking = Object.assign({}, acts.asking)
            delete asking[token]
            acts.asking = asking
            then(problem)
        }
    }
}
