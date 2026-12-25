// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The accounts that need the person (main.qml's `accountTrouble`): a warm dot on the places'
// button and on Accounts, their names said to screen readers there. Counted: an account
// switched on whose password is wanted, whose sign-in was refused, or whose last sync's problem
// lasts until something is corrected (`status_lasting`: a certificate, no server, a wrong
// address). An offline spell, a timeout or a server's wait pass by themselves: no dot, their
// words stay on the account's card. An account switched off needs nothing (review 45, R45-2).

import QtQml

QtObject {
    id: trouble

    // The accounts as the backend gives them (`sioul.accounts`, `view::accounts`): JSON.
    property string accounts: "[]"
    // Those that need the person, each named once (its address, else its id), in their order.
    readonly property var names: {
        try {
            const all = JSON.parse(trouble.accounts || "[]")
            if (!Array.isArray(all))
                return []
            const named = all.filter(a => a !== null && typeof a === "object" && a.enabled !== false
                && (a.password_wanted === true || a.sign_in_refused === true || a.status_lasting === true))
                .map(a => String(a.identity || a.address || a.id || ""))
            return named.filter((name, at) => name !== "" && named.indexOf(name) === at)
        } catch (e) {
            return []
        }
    }
    // One or more.
    readonly property bool any: trouble.names.length > 0
}
